//! PCI enumeration via a hand-written raw `EFI_PCI_IO_PROTOCOL` wrapper.
//!
//! uefi 0.26 (latest on crates.io at project start) ships no `PciIo` protocol
//! type, and neither does `uefi_raw`; per task brief §5 we drop to the raw
//! protocol definition. Layout follows UEFI spec 2.x, PCI I/O Protocol.
//!
//! M0 scope: config-space READS only (vendor/device/class + capability walk).
//! There is deliberately no write helper in this file.

use core::ffi::c_void;
#[cfg(feature = "diag")]
use core::time::Duration;
use log::info;
#[cfg(feature = "diag")]
use uefi::boot::AllocateType;
use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams, SearchType};
#[cfg(feature = "diag")]
use uefi::mem::memory_map::MemoryMap as _;
#[cfg(feature = "diag")]
use uefi::mem::memory_map::MemoryType;
use uefi::proto::unsafe_protocol;
use uefi::{Identify, Status};

pub const NVIDIA_VENDOR_ID: u16 = 0x10de;

/// Per-family gate for above-4GB staging (tx.rs sets it for 'tu10x' at the
/// top of each card's transaction; every other family keeps the exact
/// allocation path it was field-verified with). Default OFF.
#[cfg(feature = "diag")]
static TX_HIGH_STAGING: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Enable above-4GB staging for the current card's transaction.
#[cfg(feature = "diag")]
pub fn set_high_staging(on: bool) {
    TX_HIGH_STAGING.store(on, core::sync::atomic::Ordering::Relaxed);
}

/// Current above-4GB staging gate (read back for band decoupling: v2.1.8
/// allocates the FWSEC staging in the LOW band by default - issue #74
/// proved >=4GiB unreachable on TB platforms - and restores the gate for
/// the meta/signature/radix allocations).
#[cfg(feature = "diag")]
pub fn high_staging() -> bool {
    TX_HIGH_STAGING.load(core::sync::atomic::Ordering::Relaxed)
}

#[cfg(feature = "diag")]
static MEMMAP_CAPTURED: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Capture the memory map once per boot - every descriptor ending at/above
/// 2 GiB, ALL types, not just conventional: what the firmware did with the
/// high RAM is the open question behind the per-board 0x91 differences
/// (issues #16/#17/#19). Runs before the first allocation so it lands in
/// every log, success or failure.
#[cfg(feature = "diag")]
fn capture_memmap_once() {
    if MEMMAP_CAPTURED.swap(true, core::sync::atomic::Ordering::Relaxed) {
        return;
    }
    if crate::ultrafast() {
        info!("MEMMAP: ultrafast - skipped (low-memory forensics dump)");
        return;
    }
    let Ok(mmap) = boot::memory_map(MemoryType::BOOT_SERVICES_DATA) else {
        info!("MEMMAP: capture failed");
        return;
    };
    let mut lines = 0u32;
    let mut above4g = 0u32;
    for d in mmap.entries() {
        let end = d.phys_start.saturating_add((d.page_count as u64) * 4096);
        if d.ty == MemoryType::CONVENTIONAL && d.phys_start >= 0x1_0000_0000 {
            above4g += 1;
        }
        if end >= 0x8000_0000 && lines < 32 {
            info!(
                "MEMMAP: {:#x}-{:#x} ({} MiB) type={:?} attr={:?}",
                d.phys_start,
                end,
                ((d.page_count as u64) * 4096) >> 20,
                d.ty,
                d.att
            );
            lines += 1;
        }
    }
    info!("MEMMAP: {above4g} conventional descriptors above 4GB");
}

/// EFI_PCI_IO_PROTOCOL_WIDTH (only the fixed-width variants are named here).
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)] // Uint64 arrives with M1 BAR0 64-bit reads
#[repr(u32)]
pub(crate) enum PciWidth {
    Uint8 = 0,
    Uint16,
    Uint32,
    Uint64,
}

/// Safety: `this` must point to a live `PciIoRaw` for the call duration.
pub(crate) type AccessMemFn =
    unsafe extern "efiapi" fn(*mut PciIoRaw, PciWidth, bar_index: u8, offset: u64, count: usize, buffer: *mut c_void) -> Status;
/// Safety: `this` must point to a live `PciIoRaw` for the call duration.
pub(crate) type AccessCfgFn =
    unsafe extern "efiapi" fn(*mut PciIoRaw, PciWidth, offset: u32, count: usize, buffer: *mut c_void) -> Status;

#[repr(C)]
pub(crate) struct MemAccess {
    pub(crate) read: AccessMemFn,
    pub(crate) write: AccessMemFn,
}

#[repr(C)]
pub(crate) struct CfgAccess {
    pub(crate) read: AccessCfgFn,
    pub(crate) write: AccessCfgFn,
}

/// Safety: `this` must point to a live `PciIoRaw` for the call duration.
pub type MapFn = unsafe extern "efiapi" fn(
    *mut PciIoRaw,
    operation: u32, // EFI_PCI_IO_PROTOCOL_OPERATION
    host: *mut c_void,
    bytes: *mut usize,
    device: *mut u64,
    mapping: *mut *mut c_void,
) -> Status;
pub type UnmapFn = unsafe extern "efiapi" fn(*mut PciIoRaw, mapping: *mut c_void) -> Status;
pub type AllocBufFn = unsafe extern "efiapi" fn(
    *mut PciIoRaw,
    alloc_type: u32,   // EFI_ALLOCATE_TYPE
    memory_type: u32,  // EFI_MEMORY_TYPE
    pages: usize,
    host: *mut *mut c_void,
    attributes: u64,
) -> Status;
pub type FreeBufFn = unsafe extern "efiapi" fn(*mut PciIoRaw, pages: usize, host: *mut c_void) -> Status;

#[repr(C)]
pub(crate) struct PciIoRaw {
    /// EDK2 MdePkg/Include/Protocol/PciIo.h: the struct opens with TWO poll
    /// fields (PollMem, PollIo). A previous revision had only one, shifting
    /// every slot: `pci.read` landed on `Io.Write` (an unintended write
    /// primitive, rejected by firmware as UNSUPPORTED on BAR-less devices)
    /// and `get_location` landed on `Flush` (SUCCESS + untouched out-params).
    /// Offsets below are pinned by compile-time asserts.
    pub(crate) _poll_mem: *const c_void,
    pub(crate) _poll_io: *const c_void,
    pub(crate) mem: MemAccess,
    pub(crate) _io: MemAccess,
    pub(crate) pci: CfgAccess,
    pub(crate) _copy_mem: *const c_void,
    pub(crate) map: MapFn,
    pub(crate) unmap: UnmapFn,
    pub(crate) allocate_buffer: AllocBufFn,
    pub(crate) free_buffer: FreeBufFn,
    pub(crate) _flush: *const c_void,
    pub(crate) get_location:
        unsafe extern "efiapi" fn(*mut PciIoRaw, *mut usize, *mut usize, *mut usize, *mut usize) -> Status,
    /// EDK2 EFI_PCI_IO_PROTOCOL_ATTRIBUTES: (This, Operation, Attributes,
    /// OUT Result*). Get=0, Set=1, Enable=2; Result is UINT64*.
    pub(crate) attributes: unsafe extern "efiapi" fn(*mut PciIoRaw, u32, u64, *mut u64) -> Status,
    /// EDK2 PciIo.h EFI_PCI_IO_PROTOCOL_GET_BAR_ATTRIBUTES: (This,
    /// BarIndex 0..=5, OUT u64 *Supports OPTIONAL, OUT VOID **Resources
    /// OPTIONAL). Resources = an AllocateZeroPool'd buffer holding one
    /// packed EFI_ACPI_ADDRESS_SPACE_DESCRIPTOR (46 B) followed by an
    /// EFI_ACPI_END_TAG_DESCRIPTOR (2 B); the caller frees it with
    /// FreePool. AddrRangeMin (offset 14) carries the firmware-assigned
    /// base address (translation-adjusted per UEFI 2.7 semantics), AddrLen
    /// (offset 38) the BAR length.
    pub(crate) get_bar_attributes:
        unsafe extern "efiapi" fn(*mut PciIoRaw, u8, *mut u64, *mut *mut c_void) -> Status,
    pub(crate) _set_bar_attributes: *const c_void,
    pub(crate) rom_size: u64,
    pub(crate) rom_image: *const c_void,
}

// Layout pins against EDK2 PciIo.h (pointer = 8 bytes on x86_64 UEFI).
const _: () = assert!(core::mem::offset_of!(PciIoRaw, pci) == 6 * 8); // slots: PollMem,PollIo,Mem{r,w},Io{r,w} -> Pci.Read
const _: () = assert!(core::mem::offset_of!(PciIoRaw, get_location) == 14 * 8);
const _: () = assert!(core::mem::offset_of!(PciIoRaw, attributes) == 15 * 8);
const _: () = assert!(core::mem::offset_of!(PciIoRaw, get_bar_attributes) == 16 * 8);
const _: () = assert!(core::mem::offset_of!(PciIoRaw, rom_size) == 18 * 8);
const _: () = assert!(core::mem::size_of::<PciIoRaw>() == 20 * 8);

#[repr(transparent)]
#[unsafe_protocol("4cf5b200-68b8-4ca5-9eec-b23e3f50029a")]
pub struct PciIo(PciIoRaw);

impl PciIo {
    /// Borrow a synthetic protocol table (the raw-config fallback backend)
    /// through the same wrapper the firmware-backed PciIo uses. `PciIo` is
    /// repr(transparent) over `PciIoRaw`; the caller guarantees `raw` outlives
    /// the returned reference and is never passed to UEFI boot services as a
    /// protocol handle.
    pub(crate) fn from_raw_ref(raw: &PciIoRaw) -> &PciIo {
        // Safety: repr(transparent) newtype; same address/layout.
        unsafe { &*(raw as *const PciIoRaw as *const PciIo) }
    }

    /// Config-space read of `count` scalars of the given width.
    /// Status is returned to the caller; helpers below log failures
    /// (constitution §1: never swallow a read-back result silently).
    fn config_read_raw(&self, width: PciWidth, offset: u32, count: usize, buf: *mut c_void) -> Status {
        // Safety: exclusive-borrowed protocol, buffers outlive the call.
        unsafe { (self.0.pci.read)(&self.0 as *const _ as *mut _, width, offset, count, buf) }
    }

    pub fn config_read_u16(&self, offset: u32) -> u16 {
        let mut v = 0u16;
        let st = self.config_read_raw(PciWidth::Uint16, offset, 1, &mut v as *mut _ as *mut c_void);
        if st != Status::SUCCESS {
            log::error!("cfg_read16({:#06x}) status {:?}", offset, st);
        }
        v
    }

    pub fn config_read_u32(&self, offset: u32) -> u32 {
        let mut v = 0u32;
        let st = self.config_read_raw(PciWidth::Uint32, offset, 1, &mut v as *mut _ as *mut c_void);
        if st != Status::SUCCESS {
            log::error!("cfg_read32({:#06x}) status {:?}", offset, st);
        }
        v
    }

    /// DWORD config read that distinguishes a firmware-rejected access from
    /// a legal value: `None` on any non-SUCCESS status. Used by the CMP
    /// fuse-shadow PCIe capability walk / LnkCtl2 read-back.
    #[cfg(feature = "diag")]
    pub fn config_try_read_u32(&self, offset: u32) -> Option<u32> {
        let mut v = 0u32;
        let st = self.config_read_raw(PciWidth::Uint32, offset, 1, &mut v as *mut _ as *mut c_void);
        if st != Status::SUCCESS {
            log::error!("cfg_read32({:#06x}) status {:?}", offset, st);
            return None;
        }
        Some(v)
    }

    pub fn config_read_u8(&self, offset: u32) -> u8 {
        let mut v = 0u8;
        let st = self.config_read_raw(PciWidth::Uint8, offset, 1, &mut v as *mut _ as *mut c_void);
        if st != Status::SUCCESS {
            log::error!("cfg_read8({:#06x}) status {:?}", offset, st);
        }
        v
    }

    /// DWORD config write (tx/diag builds only; the default loader build
    /// must stay free of PciIo write calls). Returns true only on SUCCESS;
    /// callers still perform readback - this bool is not an execution proof.
    #[cfg(feature = "diag")]
    pub fn config_try_write_u32(&self, offset: u32, value: u32) -> bool {
        let st = unsafe {
            (self.0.pci.write)(
                &self.0 as *const _ as *mut _,
                PciWidth::Uint32,
                offset,
                1,
                &value as *const u32 as *mut c_void,
            )
        };
        if st != Status::SUCCESS {
            log::error!("cfg_write32({:#06x}) status {:?}", offset, st);
            return false;
        }
        true
    }

    /// BAR memory read of `count` u32 scalars via `Mem.Read` (M1 sampler's
    /// only window into the GPU: BAR0 MMIO). Status is returned; helpers log.
    fn mem_read_raw(&self, width: PciWidth, bar: u8, offset: u64, count: usize, buf: *mut c_void) -> Status {
        // Safety: exclusive-borrowed protocol, buffers outlive the call.
        unsafe { (self.0.mem.read)(&self.0 as *const _ as *mut _, width, bar, offset, count, buf) }
    }

    /// BAR memory write of `count` u32 scalars via `Mem.Write` (the only
    /// host-to-VRAM bulk path: BAR1 into the framebuffer).
    #[allow(dead_code)] // BAR write path: consumed by the TX transaction only
    fn mem_write_raw(&self, width: PciWidth, bar: u8, offset: u64, count: usize, buf: *mut c_void) -> Status {
        // Safety: exclusive-borrowed protocol; caller owns the source buffer.
        unsafe { (self.0.mem.write)(&self.0 as *const _ as *mut _, width, bar, offset, count, buf) }
    }

    /// Read one u32 from a BAR window (BAR0 for all M1 registers).
    pub fn bar_read_u32(&self, bar: u8, offset: u64) -> u32 {
        let mut v = 0u32;
        let st = self.mem_read_raw(PciWidth::Uint32, bar, offset, 1, &mut v as *mut _ as *mut c_void);
        if st != Status::SUCCESS {
            log::error!("bar_read32(bar {bar}, {offset:#x}) status {st:?}");
        }
        v
    }

    /// Read one u32, returning None when the device rejects the access
    /// (misaligned offset, decode error). Used by sweep loops that must
    /// distinguish "read failed" from "value zero".
    pub fn bar_try_read_u32(&self, bar: u8, offset: u64) -> Option<u32> {
        let mut v = 0u32;
        let st = self.mem_read_raw(PciWidth::Uint32, bar, offset, 1, &mut v as *mut _ as *mut c_void);
        if st != Status::SUCCESS {
            log::error!("bar_read32(bar {bar}, {offset:#x}) status {st:?}");
            return None;
        }
        Some(v)
    }

    /// PCI attributes enable (tx builds): EfiPciIoAttributeOperationEnable
    /// (op 2), which ORs `mask` into the firmware-tracked attribute set.
    /// IO|MEM|BME = 0x0700 (0x0007 is the ISA/VGA low-bit group).
    #[cfg(feature = "diag")]
    pub fn attributes_enable(&self, mask: u64) -> Status {
        let mut out = 0u64;
        // Safety: exclusive-borrowed protocol; Result outlives the call.
        let st = unsafe {
            (self.0.attributes)(&self.0 as *const _ as *mut _, 2, mask, &mut out)
        };
        if st != Status::SUCCESS {
            log::error!("attributes_enable({mask:#x}) status {st:?}");
        }
        st
    }

    /// EfiPciIoAttributeOperationEnable (op 2): OR the given bits into the
    /// device's attribute set without touching the rest.
    #[cfg(feature = "diag")]
    pub fn attributes_enable_op(&self, mask: u64) -> Status {
        self.attributes_enable(mask)
    }

    /// EfiPciIoAttributeOperationGet (op 0): the firmware-tracked attribute
    /// set (EDK2 keeps it in the PciIo device struct, not in config space).
    /// Captured before the claim so the handoff can restore the VGA
    /// forwarding subset it cleared (issue #109 chain-2 code-12 class).
    #[cfg(feature = "diag")]
    pub fn attributes_get(&self) -> Option<u64> {
        let mut attrs = 0u64;
        // Safety: exclusive-borrowed protocol; Result is the 4th argument.
        let st = unsafe {
            (self.0.attributes)(&self.0 as *const _ as *mut _, 0, 0, &mut attrs)
        };
        if st != Status::SUCCESS {
            log::error!("attributes_get status {st:?}");
            return None;
        }
        Some(attrs)
    }

    /// The PciBus-shadowed option ROM (EFI_PCI_IO_PROTOCOL RomImage/
    /// RomSize fields, pinned at slots 19/18 of PciIoRaw). This is the
    /// copy the firmware fetched at enumeration - the native-GOP path
    /// extracts the card's own GOP driver from it.
    #[cfg(feature = "diag")]
    pub fn rom_image(&self) -> Option<&[u8]> {
        // Verbatim slot dump BEFORE any use (issue #128 run 11: the log
        // went dark inside the recovery block; a garbage RomSize fed
        // straight into a copy is an unbounded allocation -> silent
        // freeze, and the flushed ptr/size pair is what localises a
        // mid-copy fault). "NATIVE-GOP" is a flush marker.
        log::info!(
            "NATIVE-GOP: PciIo RomImage slots raw: ptr={:#x} RomSize={} ({:#x})",
            self.0.rom_image as usize,
            self.0.rom_size,
            self.0.rom_size
        );
        if self.0.rom_image.is_null() || self.0.rom_size == 0 {
            return None;
        }
        if !(512..=16 * 1024 * 1024).contains(&self.0.rom_size) {
            log::info!(
                "NATIVE-GOP: RomSize {} outside the plausible option-ROM window (512..=16MiB) - treating as absent",
                self.0.rom_size
            );
            return None;
        }
        // Safety: RomImage points into a firmware-allocated buffer of
        // RomSize bytes, valid for the boot services lifetime.
        Some(unsafe {
            core::slice::from_raw_parts(self.0.rom_image as *const u8, self.0.rom_size as usize)
        })
    }



    /// THE BAR write primitive — consumed only by `tx` builds. M0/M1
    /// binaries contain no call sites (constitution §1.7 audit anchor).
    #[cfg(feature = "diag")]
    pub fn bar_write_u32(&self, bar: u8, offset: u64, v: u32) {
        // Safety: exclusive-borrowed protocol, buffers outlive the call.
        unsafe {
            let _ = (self.0.mem.write)(&self.0 as *const _ as *mut _, PciWidth::Uint32, bar, offset, 1, &v as *const _ as *mut c_void);
        };
    }

    /// PCI config-space dword write (tx builds: BAR restore after FLR).
    #[cfg(feature = "diag")]
    pub fn cfg_write_u32(&self, offset: u32, v: u32) {
        // Safety: exclusively borrowed protocol; offset must be 4-aligned.
        unsafe {
            let _ = (self.0.pci.write)(&self.0 as *const _ as *mut _, PciWidth::Uint32, offset, 1, &v as *const _ as *mut c_void);
        };
    }

    /// PCI config-space write (tx builds: BME clear + FLR trigger +
    /// COMMAND restore when the Attributes API is refused).
    #[cfg(feature = "diag")]
    pub fn cfg_write_u16(&self, offset: u32, v: u16) {
        // Safety: exclusively borrowed protocol.
        unsafe {
            let _ = (self.0.pci.write)(&self.0 as *const _ as *mut _, PciWidth::Uint16, offset, 1, &v as *const _ as *mut c_void);
        }
    }

    /// Checked WORD config write: returns whether the firmware accepted the
    /// store (CMP fuse-shadow LnkCtl2.TLS seeding records this; callers still
    /// read back the value as the verdict). Strictly a WORD store — never a
    /// DWORD write that could clobber the adjacent W1C Link Status 2 word.
    #[cfg(feature = "tx")]
    pub fn cfg_write_u16_checked(&self, offset: u32, v: u16) -> bool {
        // Safety: exclusively borrowed protocol; offset must be 2-aligned.
        let st = unsafe {
            (self.0.pci.write)(
                &self.0 as *const _ as *mut _,
                PciWidth::Uint16,
                offset,
                1,
                &v as *const _ as *mut c_void,
            )
        };
        if st != Status::SUCCESS {
            log::error!("cfg_write16({:#06x}) status {:?}", offset, st);
        }
        st == Status::SUCCESS
    }

    /// Walk the legacy capability list for the Power Management capability
    /// (ID 0x01). Read-only. `None` = no PM cap, which means the D-state
    /// cannot be evaluated at all (the device is then assumed powered on).
    #[cfg(feature = "diag")]
    pub fn pm_cap(&self) -> Option<u8> {
        crate::pci_cap_core::find_cap(
            |off| self.config_try_read_u32(u32::from(off)),
            crate::pci_cap_core::CAP_ID_PM,
        )
        .map(|(off, _)| off)
    }

    /// Walk the legacy capability list for the PCI Express capability
    /// (ID 0x10). The FLR path must locate it instead of assuming 0x78: that
    /// offset is right on every card measured here, but nothing guarantees it,
    /// and "Device Control bit 15" written into an unrelated dword is not a
    /// reset - it is an arbitrary config-space write that leaves the function
    /// untouched. Cycle-guarded and range-checked via `pci_cap_core`.
    #[cfg(feature = "diag")]
    pub fn pcie_cap(&self) -> Option<u8> {
        crate::pci_cap_core::find_cap(
            |off| self.config_try_read_u32(u32::from(off)),
            crate::pci_cap_core::CAP_ID_PCIE,
        )
        .map(|(off, _)| off)
    }

    /// PMCSR read (PM capability + 4). Bits 1:0 = PowerState.
    #[cfg(feature = "diag")]
    pub fn pmcsr(&self, cap: u8) -> u16 {
        self.config_read_u16(cap as u32 + 4)
    }

    /// PMCSR write, caller supplies the exact value.
    #[cfg(feature = "diag")]
    pub fn pmcsr_write(&self, cap: u8, v: u16) {
        self.cfg_write_u16(cap as u32 + 4, v);
    }

    /// Request D0 by clearing PMCSR.PowerState (all other bits preserved)
    /// and verify by readback. True only when the state field reads back 0.
    /// A D3hot -> D0 transition may take up to 10 ms (PCI PM spec).
    #[cfg(feature = "diag")]
    pub fn pmcsr_force_d0(&self, cap: u8) -> bool {
        let cur = self.pmcsr(cap);
        if cur & 0x3 == 0 {
            return true;
        }
        self.pmcsr_write(cap, cur & !0x3);
        boot::stall(Duration::from_millis(20));
        self.pmcsr(cap) & 0x3 == 0
    }

    /// GetBarAttributes (slot 16) for one BAR index (0..=5): returns
    /// (res_type, base, len, granularity) parsed from the protocol's
    /// EFI_ACPI_ADDRESS_SPACE_DESCRIPTOR. The base is the firmware-assigned
    /// host address (translation-adjusted), i.e. exactly the value to write
    /// back into the device's BAR after a reset. The protocol allocates the
    /// buffer (AllocateZeroPool: descriptor 46 B + end tag 2 B) - freed here
    /// with FreePool before returning. `None` = the call failed, the BAR is
    /// unassigned, or the buffer did not parse.
    ///
    /// The bookkeeping lives host-side (built at POST enumeration), so this
    /// works even when the DEVICE's config space has since gone dead - the
    /// only BAR-assignment source for a slot that reads 0xffff.
    #[cfg(feature = "diag")]
    pub fn get_bar_attributes(&self, bar_index: u8) -> Option<(u8, u64, u64, u64)> {
        type Fn = unsafe extern "efiapi" fn(
            *mut PciIoRaw,
            u8,
            *mut u64,
            *mut *mut c_void,
        ) -> Status;
        let f: Fn = unsafe { core::mem::transmute(self.0.get_bar_attributes) };
        let mut resources: *mut c_void = core::ptr::null_mut();
        let st = unsafe {
            f(
                &self.0 as *const _ as *mut _,
                bar_index,
                core::ptr::null_mut(), // Supports: not needed
                &mut resources,
            )
        };
        if st != Status::SUCCESS || resources.is_null() {
            info!(
                "BAR-BOOKKEEPING: GetBarAttributes({bar_index}) -> {st:?}{}",
                if resources.is_null() { " (null buffer)" } else { "" }
            );
            return None;
        }
        // Safety: the protocol handed us an AllocateZeroPool'd buffer of
        // descriptor + end tag (>= 48 bytes); we read only the first 46.
        let parsed = {
            let buf =
                unsafe { core::slice::from_raw_parts(resources.cast::<u8>(), 46) };
            parse_bar_descriptor(buf)
        };
        if let Some(p) = core::ptr::NonNull::new(resources.cast::<u8>()) {
            let _ = unsafe { boot::free_pool(p) };
        }
        parsed
    }

    /// Coherent common-buffer DMA allocation (AllocateBuffer + Map).
    /// TOTORONG craft uses EfiReservedMemoryType, but consumer firmware
    /// (observed on AD107M) rejects it with INVALID_PARAMETER — fall back
    /// through legal coherent memory types before giving up.
    #[cfg(feature = "diag")]
    pub fn dma_alloc(&self, len: usize) -> Result<DmaBuffer, Status> {
        capture_memmap_once();
        // Above-4GB staging first, gated per family (see set_high_staging):
        // issues #14/#16 (2026-10-28) - the booter's first host DMA pulls
        // the WprMeta into SEC2 DMEM, and on some Turing cards a sub-4GB
        // meta is rejected with halt code 0x91 (cmp50hx v2.63: a locked
        // card blocks sub-4GB sysmem reads - "exit 0x91"; chenxluo v61
        // moved all TU102 SEC buffers above 4GB) while identical bytes pass
        // below 4GB elsewhere. The reference driver itself stages the meta
        // above 4GB (live dump 0x110BB0000) and passes a 64-bit mailbox
        // pair, so the high path is the driver-exact configuration.
        if !TX_HIGH_STAGING.load(core::sync::atomic::Ordering::Relaxed) {
            if !crate::ultrafast() {
                info!("DMA alloc: family not gated for >4GB staging - legacy PciIo path");
            }
        } else if let Ok(b) = self.dma_alloc_high(len) {
            return Ok(b);
        } else {
            info!("DMA alloc: >4GB allocation failed - falling back to PciIo path");
        }
        // Canonical EFI_MEMORY_TYPE numbering (UEFI spec): BS-Data=4,
        // RS-Data=6. EfiReserved(0) is included only to reproduce the
        // documented EDK2 rejection for the record; the legal set for
        // PciIo.AllocateBuffer is exactly {EfiBootServicesData,
        // EfiRuntimeServicesData} (PciRootBridgeIo.c).
        const TYPES: [(u32, &str); 3] = [
            (4, "EfiBootServicesData"),
            (6, "EfiRuntimeServicesData"),
            (0, "EfiReserved(spec-rejected)"),
        ];
        let pages = len.div_ceil(4096);
        for (mt, name) in TYPES {
            let mut host: *mut c_void = core::ptr::null_mut();
            // Safety: out-params outlive the call; protocol exclusively borrowed.
            let st = unsafe {
                (self.0.allocate_buffer)(
                    &self.0 as *const _ as *mut _,
                    0, // AllocateAnyPages
                    mt,
                    pages,
                    &mut host,
                    0,
                )
            };
            if st != Status::SUCCESS || host.is_null() {
                log::info!("DMA alloc: memtype {name} rejected ({st:?})");
                continue;
            }
            let mut bytes = pages * 4096;
            let mut device: u64 = 0;
            let mut mapping: *mut c_void = core::ptr::null_mut();
            // Safety: as above; host block is valid for `pages` pages.
            let st = unsafe {
                (self.0.map)(
                    &self.0 as *const _ as *mut _,
                    2, // EfiPciOperationBusMasterCommonBuffer
                    host,
                    &mut bytes,
                    &mut device,
                    &mut mapping,
                )
            };
            if st != Status::SUCCESS {
                log::info!("DMA map: memtype {name} failed ({st:?})");
                let _st = unsafe { (self.0.free_buffer)(&self.0 as *const _ as *mut _, pages, host) };
                continue;
            }
            // The band is derived from the actual device address, not from
            // which branch ran (issue #19: a "HIGH" label on a sub-4GB
            // address is worse than no label).
            let band = if device >= 0x1_0000_0000 { "HIGH" } else { "LOW" };
            if !crate::ultrafast() {
                log::info!("DMA alloc: {pages} pages memtype={name} dev={device:#x} [{band}] (PciIo)");
            }
            return Ok(DmaBuffer {
                pci: self as *const PciIo,
                host: host as *mut u8,
                dev: device,
                mapping,
                pages,
                len,
                released: false,
                high: false,
            });
        }
        Err(Status::OUT_OF_RESOURCES)
    }

    /// Above-4GB staging allocation (raw boot-services pages). The device
    /// address is the physical address: the falcon FBIF is programmed in
    /// PHYSICAL mode and EDK2 PciIo.Map is an identity mapping without an
    /// IOMMU driver (issue #1 arbitration), so there is no Map bookkeeping
    /// on this path - `release` frees via boot::free_pages. Turing GSP/SEC2
    /// are 64-bit DMA masters (the driver itself stages at 0x110BB0000).
    #[cfg(feature = "diag")]
    fn dma_alloc_high(&self, len: usize) -> Result<DmaBuffer, Status> {
        const FOUR_GB: u64 = 0x1_0000_0000;
        let pages = len.div_ceil(4096);
        // MaxAddress(u64::MAX) is NOT "allocate at the top of RAM": DxeCore's
        // CoreFindFreePagesI selects the highest free range UNDER the cap
        // (Target=0, best match = DescEnd > Target), and on the field boards
        // that range sat at 1-2 GiB - v2.1.1's "HIGH" allocations landed at
        // 0x81e83000 et al (issues #17/#19). Walk the memory map ourselves
        // and AllocateAddress inside a conventional descriptor at/above
        // 4 GiB: per spec this lands exactly at the requested address or
        // fails, so placement is deterministic on any firmware.
        let mmap = boot::memory_map(MemoryType::BOOT_SERVICES_DATA)
            .map_err(|_| Status::OUT_OF_RESOURCES)?;
        let mut candidates = 0u32;
        let mut failed = 0u32;
        for d in mmap.entries() {
            if d.ty != MemoryType::CONVENTIONAL {
                continue;
            }
            let base = d.phys_start;
            let end = base.saturating_add((d.page_count as u64) * 4096);
            let start = base.max(FOUR_GB);
            if start >= end || (end - start) < (pages as u64) * 4096 {
                continue;
            }
            candidates += 1;
            if let Ok(ptr) = boot::allocate_pages(
                AllocateType::Address(start),
                MemoryType::BOOT_SERVICES_DATA,
                pages,
            ) {
                let dev = ptr.as_ptr() as usize as u64;
                let band = if dev >= FOUR_GB { "HIGH" } else { "LOW" };
                if !crate::ultrafast() {
                    info!(
                        "DMA alloc: {pages} pages memtype=EfiBootServicesData {band} dev={dev:#x} (descriptor {base:#x}+{:#x})", (d.page_count as u64) * 4096
                    );
                }
                return Ok(DmaBuffer {
                    pci: self as *const PciIo,
                    host: ptr.as_ptr(),
                    dev,
                    mapping: core::ptr::null_mut(),
                    pages,
                    len,
                    released: false,
                    high: true,
                });
            }
            failed += 1;
            if failed >= 4 {
                break;
            }
        }
        // Full map picture is already captured once per boot (capture_memmap_once,
        // called from dma_alloc before any allocation).
        info!(
            "DMA alloc: no usable >4GB conventional space (candidates={candidates} failed={failed})"
        );
        Err(Status::NOT_FOUND)
    }

    /// Bulk u32 read from a BAR window (used for the PROM CRC pass).
    pub fn bar_read_u32_buf(&self, bar: u8, offset: u64, buf: &mut [u32]) -> Status {
        self.mem_read_raw(PciWidth::Uint32, bar, offset, buf.len(), buf.as_mut_ptr() as *mut c_void)
    }

    /// Bulk u32 write into a BAR window (VRAM fallback staging via BAR1).
    /// `buf.len()` must be a multiple of 4.
    #[allow(dead_code)] // BAR write path: consumed by the TX transaction only
    pub fn bar_write_buf(&self, bar: u8, offset: u64, buf: &[u8]) -> Status {
        self.mem_write_raw(PciWidth::Uint32, bar, offset, buf.len() / 4, buf.as_ptr() as *mut c_void)
    }

    /// (segment, bus, device, function) as UINTN scalars per spec.
    pub fn get_location(&self) -> Option<(usize, usize, usize, usize)> {
        let (mut seg, mut bus, mut dev, mut fun) = (0usize, 0usize, 0usize, 0usize);
        // Safety: out-params outlive the call and are correctly typed.
        let st = unsafe {
            (self.0.get_location)(&self.0 as *const _ as *mut _, &mut seg, &mut bus, &mut dev, &mut fun)
        };
        if st != Status::SUCCESS {
            log::error!("get_location status {:?}", st);
            return None;
        }
        Some((seg, bus, dev, fun))
    }
}

/// Coherent DMA buffer. Release is EXPLICIT (`release`) so the transaction's
/// unwind can verify nobody freed twice or leaked — no silent Drop.
#[cfg(feature = "diag")]
#[allow(dead_code)] // consumed by the fwsec/booter wiring tranche
pub struct DmaBuffer {
    /// Owning PciIo interface pointer for Drop cleanup (the protocol
    /// outlives every DmaBuffer in the loader transaction).
    pci: *const PciIo,
    pub host: *mut u8,
    pub dev: u64,
    pub mapping: *mut c_void,
    pub pages: usize,
    pub len: usize,
    released: bool,
    /// true = raw boot-services allocation above 4GB (dma_alloc_high):
    /// `release` must free via boot::free_pages, skipping the PciIo
    /// unmap/free_buffer pair (there is no mapping to undo).
    high: bool,
}

#[cfg(feature = "diag")]
impl DmaBuffer {
    /// Unmap + free. Idempotent (second call is a no-op returning true).
    /// Returns false if the firmware rejected the unmap — caller must log
    /// and refuse to proceed (unwind contract).
    #[allow(dead_code)] // consumed by the fwsec/booter wiring tranche
    pub fn release(&mut self, pci: &PciIo) -> bool {
        if self.released {
            return true;
        }
        self.released = true;
        if self.high {
            // Raw boot-services allocation (dma_alloc_high): no PciIo
            // mapping to undo - free via the matching boot service.
            return match core::ptr::NonNull::new(self.host) {
                Some(p) => {
                    // Safety: live allocation from boot::allocate_pages.
                    unsafe { boot::free_pages(p, self.pages) }.is_ok()
                }
                None => false,
            };
        }
        // Safety: buffer still mapped/allocated; protocol outlives boot.
        unsafe {
            let s1 = (pci.0.unmap)(&pci.0 as *const _ as *mut _, self.mapping);
            let s2 = (pci.0.free_buffer)(&pci.0 as *const _ as *mut _, self.pages, self.host as *mut c_void);
            s1 == Status::SUCCESS && s2 == Status::SUCCESS
        }
    }
}

#[cfg(feature = "diag")]
impl Drop for DmaBuffer {
    fn drop(&mut self) {
        if self.released {
            return;
        }
        // Safety: the PciIo protocol is opened by the caller for the whole
        // transaction and all DmaBuffers are locals inside that scope.
        let pci = unsafe { &*self.pci };
        if !self.release(pci) {
            log::info!("DMA release FAILED during cleanup (host={:p} pages={})", self.host, self.pages);
        }
    }
}

/// Root-port/bridge register snapshot for the "#276 dead slot" families: a
/// downstream slot whose functions read vendor 0xffff while the card itself
/// is demonstrably alive (its GOP drives the console - scanout is autonomous
/// once the display pipeline is programmed). The discriminators (D-state,
/// Link Disable, Link Active, and the CURRENT secondary bus number vs. the
/// one the dead function's handle was created under) all live on the PORT,
/// not on the dead function.
#[cfg(feature = "diag")]
#[derive(Debug, Clone, Copy)]
pub struct PortDiagRaw {
    /// 0x18: primary/secondary/subordinate bus numbers, as programmed NOW.
    pub buses: u32,
    pub pmcsr: Option<u16>,
    pub lnkcap: Option<u32>,
    pub lnkctl: Option<u16>,
    pub lnksta: Option<u16>,
    pub bcr: Option<u16>,
    /// PCIe Slot Capabilities (+0x14 u32) when the PCIe capability exists.
    pub slot_cap: Option<u32>,
    /// PCIe Slot Control (+0x18 u16) when the PCIe capability exists.
    pub slot_ctl: Option<u16>,
    /// PCIe Slot Status (+0x1a u16) when the PCIe capability exists.
    pub slot_sta: Option<u16>,
}

/// Read-only snapshot off a bridge/root-port's own PciIo handle. Every
/// lookup walks the capability list instead of assuming standard offsets.
#[cfg(feature = "diag")]
pub fn read_port_diag(pci: &PciIo) -> PortDiagRaw {
    let buses = pci.config_read_u32(0x18);
    let pmcsr = pci.pm_cap().map(|c| pci.pmcsr(c));
    let (lnkcap, lnkctl, lnksta, slot_cap, slot_ctl, slot_sta) = match pci.pcie_cap() {
        Some(c) => (
            // Link Capabilities is a 32-bit register (bits 23:16 carry ClockPM
            // / DLLLA-reporting / LBNC; a u16 read lost them - issue #360).
            Some(pci.config_read_u32(c as u32 + 0x0c)),
            Some(pci.config_read_u16(c as u32 + 0x10)),
            Some(pci.config_read_u16(c as u32 + 0x12)),
            // Issue #445 post-SBR parent-port snapshot: Slot Capabilities
            // (+0x14), Slot Control (+0x18), Slot Status (+0x1a). Read-only,
            // same capability walk; None when the port has no PCIe cap.
            Some(pci.config_read_u32(c as u32 + 0x14)),
            Some(pci.config_read_u16(c as u32 + 0x18)),
            Some(pci.config_read_u16(c as u32 + 0x1a)),
        ),
        None => (None, None, None, None, None, None),
    };
    let bcr = Some(pci.config_read_u16(0x3e));
    PortDiagRaw {
        buses,
        pmcsr,
        lnkcap,
        lnkctl,
        lnksta,
        bcr,
        slot_cap,
        slot_ctl,
        slot_sta,
    }
}

/// Ladder choice for a bridge whose downstream function(s) read vendor
/// 0xffff. Pure function: sim/src/port_diag.rs mirrors this body verbatim
/// and unit-tests the ordering (the loader is UEFI-target-only and cannot
/// run host tests).
#[cfg(feature = "diag")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviveLever {
    /// Link up, D0, and the dead fn's recorded bus matches the port's current
    /// secondary bus - a genuinely paradoxical capture; log the anomaly, take
    /// no lever.
    NoneHealthy,
    /// Link up AND the port's secondary bus no longer matches the bus the
    /// dead function's handle was created under - the device was RELOCATED by
    /// firmware renumbering, not powered down. Memory TLPs route by window and
    /// still land (the console keeps updating); config TLPs route by bus
    /// number and master-abort (exactly "console alive, config 0xffff"). No
    /// revival applies - a living device is never "revived"; relocation-aware
    /// discovery is the follow-up.
    NoneRelocated,
    /// PMCSR power state != D0 - park the port back at D0 first. A parked
    /// port stops its LTSSM, so the other levers are meaningless under it.
    PmcsrD0,
    /// Link Control "Link Disable" (bit 4) set - clear it; the LTSSM
    /// retrains. A secondary bus reset also clears this bit.
    ClearLinkDisable,
    /// Software-visible state is clean but the link is not active - force it:
    /// Secondary Bus Reset (Bridge Control bit 6) drives a hot reset that
    /// clears Link Disable and kicks the LTSSM out of a stuck L2/L3-Ready
    /// (a PME_Turn_Off handshake whose power-removal step never came - the
    /// #276 board has no ACPI rail resource to finish it).
    SecondaryBusReset,
}

/// Raw capture plus the decoded fields and the chosen lever.
#[cfg(feature = "diag")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PortState {
    pub d_state: u8,
    pub link_disable: bool,
    pub link_active: bool,
    pub speed: u8,
    pub width: u8,
    pub sec_bus: u8,
    pub relocated: bool,
    pub lever: ReviveLever,
}

/// Ladder ordering: D-state first (a parked port stops its LTSSM, so the
/// other levers are meaningless under it), then Link Disable (software-
/// commanded down), then the SBR hammer. "Link up" with a stale recorded bus
/// is relocation, not death - never "revive" a living device. `None` in the
/// capability slots means the walk found nothing; treated as healthy defaults
/// (D0 / not disabled / link assumed ACTIVE) so a port whose state cannot be
/// read never triggers a lever on its own.
///
/// sim/src/port_diag.rs mirrors this body verbatim - keep them identical.
#[cfg(feature = "diag")]
pub fn decode_port_state(
    pmcsr: Option<u16>,
    lnkctl: Option<u16>,
    lnksta: Option<u16>,
    lnkcap: Option<u32>,
    sec_bus: u8,
    dead_recorded_bus: Option<u8>,
) -> PortState {
    let d_state = (pmcsr.unwrap_or(0) & 0x3) as u8;
    let link_disable = lnkctl.map(|v| v & 0x10 != 0).unwrap_or(false);
    // DLLLA (Data Link Layer Link Active) is LnkSta bit 13 (0x2000); bit 14
    // (0x4000) is Link Bandwidth Management Status (PCIe spec; Linux
    // pci_regs.h PCI_EXP_LNKSTA_DLLLA/LBMS, pciutils and EDK2 all agree).
    // The bit-14 test added 2026-11-22 was a misdiagnosis: the TU106 PEG
    // port read 0xD101 (link verifiably up) with bit 13 clear and bit 14
    // (LBMS, sticky after a retrain) set. DL_ACT is only populated when the
    // port advertises DLLLA reporting (LnkCap bit 20, 0x100000); the old
    // u16 lnkcap read could not even see that bit. Issue #360 (2026-12-26,
    // RTX 4070 Ti SUPER root port 00:06.0) read LnkSta 0x3044 - Gen4 x4,
    // SLC + DLLLA bit 13 set, LBMS clear - and the bit-14 test printed LA=0
    // on a live link. So: use bit 13 when DLLLARC is advertised, otherwise
    // fall back to trained geometry (negotiated width != 0, Link Training
    // bit 11 clear).
    let link_active = match (lnksta, lnkcap) {
        (None, _) => true,
        (Some(v), Some(c)) if c & 0x0010_0000 != 0 => v & 0x2000 != 0,
        (Some(v), _) => v & 0x0800 == 0 && (v >> 4) & 0x3f != 0,
    };
    let speed = (lnksta.unwrap_or(0) & 0xf) as u8;
    let width = ((lnksta.unwrap_or(0) >> 4) & 0x3f) as u8;
    let relocated = link_active && dead_recorded_bus.map(|b| b != sec_bus).unwrap_or(false);
    let lever = if d_state != 0 {
        ReviveLever::PmcsrD0
    } else if link_disable {
        ReviveLever::ClearLinkDisable
    } else if !link_active {
        ReviveLever::SecondaryBusReset
    } else if relocated {
        ReviveLever::NoneRelocated
    } else {
        ReviveLever::NoneHealthy
    };
    PortState { d_state, link_disable, link_active, speed, width, sec_bus, relocated, lever }
}

/// LnkSta bit 11 (0x0800): Link Training in progress. Exposed separately
/// from `decode_port_state` so the #445 post-SBR snapshot can report the raw
/// bit without changing the ladder decode semantics. Mirrored verbatim in
/// sim/src/port_diag.rs - keep them identical.
#[cfg(feature = "diag")]
pub fn link_training(lnksta: Option<u16>) -> bool {
    lnksta.map(|v| v & 0x0800 != 0).unwrap_or(false)
}

/// True when a parent bridge's bus-number dword (config 0x18: primary,
/// secondary, subordinate, reserved byte) covers `gpu_bus` in its current
/// secondary..=subordinate range. Mirrored verbatim in sim/src/port_diag.rs -
/// keep them identical.
#[cfg(feature = "diag")]
pub fn bus_range_covers(buses: u32, gpu_bus: u8) -> bool {
    let sec = ((buses >> 8) & 0xff) as u8;
    let sub = ((buses >> 16) & 0xff) as u8;
    gpu_bus >= sec && gpu_bus <= sub
}

/// #445 parent-port bus restore target (config 0x18): restore the recorded
/// pre-SBR secondary/subordinate bytes while preserving the CURRENT primary
/// bus number and reserved byte (the #276 routing-isolation restore writes
/// the same fields; preserving the rest keeps this a surgical parent-only
/// write). Mirrored verbatim in sim/src/port_diag.rs - keep them identical.
#[cfg(feature = "diag")]
pub fn restore_bus_range(cur: u32, recorded: u32) -> u32 {
    (cur & !0x00ff_ff00) | (recorded & 0x00ff_ff00)
}

/// #445: true when the post-SBR link state calls for the one-shot Link
/// Retrain fallback: link inactive per `decode_port_state`, Link Training
/// bit 11 stuck set, or negotiated width zero. Mirrored verbatim in
/// sim/src/port_diag.rs - keep them identical.
#[cfg(feature = "diag")]
pub fn link_needs_retrain(st: &PortState, lnksta: Option<u16>) -> bool {
    !st.link_active || link_training(lnksta) || st.width == 0
}

/// #518: true when a live, non-training post-SBR link settled at a narrower
/// width than recorded before SBR (e.g. Gen1 x16 -> Gen3 x8 immediately on
/// SBR exit while GFW_BOOT was still settling). Mirrored verbatim in
/// sim/src/port_diag.rs - keep them identical.
#[cfg(feature = "diag")]
pub fn link_width_downgraded(pre_width: u8, post: &PortState, post_lnksta: Option<u16>) -> bool {
    pre_width > 0
        && post.link_active
        && !link_training(post_lnksta)
        && post.width > 0
        && post.width < pre_width
}

/// Parse one ACPI address-space descriptor from a GetBarAttributes Resources
/// buffer. Packed EFI_ACPI_ADDRESS_SPACE_DESCRIPTOR (EDK2 Acpi10.h, 46 B):
/// `Desc`@0 (large-item tag 0x8A QWord / 0x87 DWORD), `Len`@1 u16 (body
/// length = sizeof-3), `ResType`@3 (0 = memory, 1 = I/O),
/// `AddrSpaceGranularity`@6 u64, `AddrRangeMin`@14 u64 (the firmware-
/// assigned base, translation-adjusted), `AddrRangeMax`@22 u64 (the BAR's
/// alignment), `AddrTranslationOffset`@30 u64, `AddrLen`@38 u64 (the BAR
/// length). Returns (res_type, base, len, granularity).
///
/// sim/src/port_diag.rs mirrors this body verbatim - keep them identical.
#[cfg(feature = "diag")]
pub fn parse_bar_descriptor(buf: &[u8]) -> Option<(u8, u64, u64, u64)> {
    if buf.len() < 46 {
        return None;
    }
    let tag = buf[0];
    if tag != 0x8A && tag != 0x87 {
        return None;
    }
    let res_type = buf[3];
    let rd = |o: usize| -> Option<u64> {
        let s = buf.get(o..o + 8)?;
        Some(u64::from_le_bytes(s.try_into().ok()?))
    };
    let gran = rd(6)?;
    let min = rd(14)?;
    let len = rd(38)?;
    Some((res_type, min, len, gran))
}

/// One NVIDIA display adapter found by [`enumerate`] (function 0 only).
/// `handle == None` means the raw-config fallback target: the UEFI firmware
/// hid this function from the PciIo handle database (issue #541/#484 shape),
/// so config/BAR access goes through the synthetic PciRootBridgeIo backend.
#[derive(Clone, Copy)]
pub struct FoundGpu {
    pub handle: Option<uefi::Handle>,
    pub device_id: u16,
    pub seg: usize,
    pub bus: usize,
    pub dev: usize,
    pub fun: usize,
}

/// Enumerate all PCI(e) devices; NVIDIA (10de) ones get the capability walk.
/// Read-only: config-space reads only, zero writes (constitution §1.7/M0).
/// Returns EVERY NVIDIA display adapter (class 03, function 0) found, in
/// firmware enumeration order.
///
/// Multi-GPU (2026-10-27): the caller decides what runs - the TX phase
/// processes every supported card in this order (see `select_tx_targets`),
/// the M1 sample takes the first. A `\tx-select-bdf.txt` marker
/// ("bb:dd.f" or "dddd:bb:dd.f", hex) pins exactly one card instead.
pub fn enumerate() -> alloc::vec::Vec<FoundGpu> {
    info!("PHASE: ENUMERATE (read-only)");
    let handles = match boot::locate_handle_buffer(SearchType::ByProtocol(&PciIo::GUID)) {
        Ok(h) => h,
        Err(e) => {
            info!("ENUMERATE: locate_handle_buffer failed: {:?}", e.status());
            return alloc::vec::Vec::new();
        }
    };
    info!("ENUMERATE: {} PciIo handles", handles.len());

    let mut candidates: alloc::vec::Vec<FoundGpu> = alloc::vec::Vec::new();
    // Non-display NVIDIA functions on the same bus/device are the cheap hint
    // that a hidden function 0 may exist behind the same endpoint (#541/#484).
    let mut nv_aux_hints: alloc::vec::Vec<(usize, usize, usize)> = alloc::vec::Vec::new();
    for handle in handles.iter() {
        // Safety: GetProtocol performs no driver binding; protocol
        // interface stays valid while the handle lives (all of boot time).
        let proto = unsafe {
            boot::open_protocol::<PciIo>(
                OpenProtocolParams {
                    handle: *handle,
                    agent: boot::image_handle(),
                    controller: None,
                },
                OpenProtocolAttributes::GetProtocol,
            )
        };
        let pci = match proto {
            Ok(p) => p,
            Err(e) => {
                info!("ENUMERATE: open_protocol failed on {:?}: {:?}", handle, e.status());
                continue;
            }
        };

        // Location first: it doubles as an interface sanity probe.
        let (seg, bus, dev, fun) = match pci.get_location() {
            Some(loc) => loc,
            None => {
                info!("ENUMERATE: no location on {:?}, skip", handle);
                continue;
            }
        };

        let vendor = pci.config_read_u16(0x00);
        let device = pci.config_read_u16(0x02);
        if vendor == 0xffff || vendor == 0x0000 {
            // Dead functions are the raw material of the #276 discrimination
            // (a slot that reads 0xffff while the card itself is alive) - and
            // they are exactly what the ultrafast profile would hide, since
            // the stock empty-slot line is gated. The bench round of
            // 2026-11-22 proved the blind spot is real: the ASMedia bridge
            // 04:00.0 vanished from one boot's enumeration with no trace in
            // the log. One unconditional line per dead function, so even an
            // ultrafast round leaves the intermittent shape on the stick.
            #[cfg(feature = "diag")]
            info!(
                "PORT-DIAG: {seg:04x}:{bus:02x}:{dev:02x}.{fun} DEAD (vendor {vendor:#06x}) - judged by SLOT-REVIVE only when \\tx-revive-dead-slot.txt is armed"
            );
            if !crate::ultrafast() {
                info!("PCI {:04x}:{:02x}:{:02x}.{} empty slot (vendor {:#06x})", seg, bus, dev, fun, vendor);
            }
            continue;
        }
        let class = pci.config_read_u32(0x08) >> 16; // class<<8 | subclass
        if !crate::ultrafast() {
            info!(
                "PCI {:04x}:{:02x}:{:02x}.{} {:04x}:{:04x} class {:06x}",
                seg, bus, dev, fun, vendor, device, class
            );
        }

        // PORT-DIAG: unconditional register snapshot of every PCI-to-PCI
        // bridge/root port - deliberately NOT ultrafast-gated, because it is
        // the discriminator for the "#276 dead slot" families (link down vs
        // bus renumbering) and costs one config pass per bridge. The dead
        // function itself has nothing to read (its config space is what
        // returns 0xffff); the state that explains it lives up here.
        #[cfg(feature = "diag")]
        if class >> 8 == 0x06 && class & 0xff == 0x04 {
            let d = read_port_diag(&pci);
            let st = decode_port_state(
                d.pmcsr,
                d.lnkctl,
                d.lnksta,
                d.lnkcap,
                ((d.buses >> 8) & 0xff) as u8,
                None,
            );
            info!(
                "PORT-DIAG: {seg:04x}:{bus:02x}:{dev:02x}.{fun} buses={:#010x} pmcsr={:?} lnkctl={:?} lnksta={:?} lnkcap={:?} bcr={:?} | D{} ldis={} LA={} spd=x{} w=x{} secbus=0x{:02x}",
                d.buses, d.pmcsr, d.lnkctl, d.lnksta, d.lnkcap, d.bcr,
                st.d_state, st.link_disable as u8, st.link_active as u8, st.speed, st.width,
                st.sec_bus
            );
        }

        if vendor == NVIDIA_VENDOR_ID {
            // Candidate = NVIDIA display adapter (class 03), function 0.
            // Other NVIDIA functions (HDA audio, NICs) are logged but never
            // selected - the old first-fun-0 rule could match those.
            if fun == 0 && class >> 8 == 0x03 {
                candidates.push(FoundGpu {
                    handle: Some(*handle),
                    device_id: device,
                    seg, bus, dev, fun,
                });
            } else {
                let key = (seg, bus, dev);
                if !nv_aux_hints.contains(&key) {
                    nv_aux_hints.push(key);
                }
            }
            if !crate::ultrafast() {
                describe_nvidia(&pci, seg, bus, dev, fun, device);
            }
        }
    }
    // Raw-config fallback (issue #541): firmware may hide the dGPU display
    // function and its root port from the PciIo handle table while leaving
    // auxiliary functions on the same bus/device enumerated. Probe those
    // hints (or, when there are none, a full raw config scan) through the
    // covering PciRootBridgeIo; only a valid 10de class-03 fn0 with a decoded
    // BAR0 becomes a handle-less target.
    if candidates.is_empty() {
        let raw_found = if nv_aux_hints.is_empty() {
            info!("RAW-PCI: no NVIDIA PciIo display candidate and no auxiliary hint - running full raw-config fallback scan");
            crate::raw_pci::scan_all_display(&[])
        } else {
            crate::raw_pci::probe_hidden_from_hints(&nv_aux_hints, &[])
        };
        if let Some(d) = raw_found {
            crate::raw_pci::log_parent_bridges(d.seg, d.bus as u8);
            info!(
                "ENUMERATE: raw-config fallback target 10de:{:04x} @ {:04x}:{:02x}:{:02x}.{} (handle-less: PciRootBridgeIo config + BAR memory path)",
                d.device_id, d.seg, d.bus, d.dev, d.fun
            );
            candidates.push(FoundGpu {
                handle: None,
                device_id: d.device_id,
                seg: d.seg,
                bus: d.bus,
                dev: d.dev,
                fun: d.fun,
            });
        } else if !nv_aux_hints.is_empty() {
            // Even on a raw-probe miss, dump the hidden parent bridge state
            // through raw config (issue #541 diagnostic: the root port handle
            // is absent too, but its config space may still be readable).
            for &(seg, bus, _dev) in nv_aux_hints.iter() {
                crate::raw_pci::log_parent_bridges(seg, bus as u8);
            }
        }
    }
    if candidates.len() > 1 {
        info!("ENUMERATE: {} NVIDIA display adapters present:", candidates.len());
        for c in candidates.iter() {
            info!(
                "ENUMERATE:   candidate {:04x}:{:02x}:{:02x}.{} dev=10de:{:04x}",
                c.seg, c.bus, c.dev, c.fun, c.device_id
            );
        }
    }
    candidates
}

/// TX target selection. Default (no marker): EVERY supported card runs, in
/// enumeration order - one boot unlocks the whole board, and a card that is
/// already unlocked (EALREADY) or unsupported simply yields to the next.
/// A `\tx-select-bdf.txt` marker pins exactly one card instead; a pinned
/// BDF that matches nothing (or an unparsable marker) refuses to guess and
/// returns an empty set - the stick owner asked for a specific card and no
/// other one may run.
#[cfg(feature = "diag")]
pub fn select_tx_targets(all: &[FoundGpu]) -> alloc::vec::Vec<FoundGpu> {
    // read_asset, NOT read_boot_file: the three states matter (issue #106
    // zero-byte lesson). Absent = no pin, default order. Ok(Some) = parse.
    // Err (zero-byte/corrupt/short read) must NOT fall through to the
    // default - a broken pin silently unlocking every card is the worst
    // outcome for a pin switch, so refuse alongside the unparsable case.
    match crate::config::select_bdf_tx() {
        Err(_) => {
            info!("ENUMERATE: tx-select-bdf.txt present but unreadable (zero-byte/corrupt) - refusing to guess, TX skipped");
            alloc::vec::Vec::new()
        }
        Ok(None) => {
            if all.len() > 1 {
                info!(
                    "ENUMERATE: no tx-select-bdf marker - every supported card runs, in enumeration order ({} found)",
                    all.len()
                );
            }
            all.to_vec()
        }
        Ok(Some(raw)) => match parse_bdf(&raw) {
            Some(bdf) => {
                for c in all.iter() {
                    if (c.seg, c.bus, c.dev, c.fun) == bdf {
                        info!(
                            "ENUMERATE: tx-select-bdf matched {:04x}:{:02x}:{:02x}.{} - only this card runs",
                            c.seg, c.bus, c.dev, c.fun
                        );
                        return alloc::vec![*c];
                    }
                }
                info!(
                    "ENUMERATE: tx-select-bdf {:04x}:{:02x}:{:02x}.{} matches no candidate - refusing to guess, TX skipped",
                    bdf.0, bdf.1, bdf.2, bdf.3
                );
                alloc::vec::Vec::new()
            }
            None => {
                info!("ENUMERATE: tx-select-bdf.txt unparsable (want bb:dd.f or dddd:bb:dd.f hex) - refusing to guess, TX skipped");
                alloc::vec::Vec::new()
            }
        },
    }
}

/// Parse "bb:dd.f" or "dddd:bb:dd.f" (hex, whitespace/NUL tolerant). Shared by
/// `select_tx_targets` (tx builds) and `select_sample_targets` (every build)
/// below - pure string parsing, nothing tx-feature-specific about it.
fn parse_bdf(raw: &[u8]) -> Option<(usize, usize, usize, usize)> {
    let clean: alloc::vec::Vec<u8> = raw
        .iter()
        .copied()
        .filter(|b| !b.is_ascii_whitespace() && *b != 0)
        .collect();
    let s = core::str::from_utf8(&clean).ok()?;
    let (seg, rest) = if s.matches(':').count() == 2 {
        let (a, b) = s.split_once(':')?;
        (usize::from_str_radix(a, 16).ok()?, b)
    } else {
        (0, s)
    };
    let (bus_s, devfun) = rest.split_once(':')?;
    let (dev_s, fun_s) = devfun.split_once('.')?;
    let bus = usize::from_str_radix(bus_s, 16).ok()?;
    let dev = usize::from_str_radix(dev_s, 16).ok()?;
    let fun = usize::from_str_radix(fun_s, 16).ok()?;
    Some((seg, bus, dev, fun))
}

/// Read-only M1 SAMPLE-phase target selection (bug report: SAMPLE always ran
/// `gpus.first()`, ignoring `tx-select-bdf.txt`, so on a multi-GPU box the
/// cold-state register sweep could pin a different card than the TX phase).
/// Marker semantics: absent = the FIRST card only - today's field-proven
/// default, cost unchanged on machines without the marker (a full sweep per
/// card on default multi-GPU boots would be a silent cost regression);
/// parsed+matched = only that one card (the actual bug being fixed: SAMPLE
/// and TX then agree on the same pinned card); parsed+unmatched/unparsable
/// = none (the operator explicitly asked to pin a card and it did not match
/// - refusing beats silently sweeping everything).
///
/// Available in every build, not just `tx` ones - SAMPLE has no feature gate.
/// That means it cannot use `tx::read_asset`'s three-state read (that module
/// is `tx`-gated); it uses `chainload::boot_volume_read` instead, which only
/// distinguishes present/absent, not absent/corrupt. For this read-only phase
/// that is an accepted, lower-stakes tradeoff: the worst a corrupt marker can
/// do here is skip or retarget a register dump, not touch anything.
pub fn select_sample_targets(all: &[FoundGpu]) -> alloc::vec::Vec<FoundGpu> {
    match crate::config::select_bdf_sample() {
        None => all.first().into_iter().cloned().collect(),
        Some(raw) => match parse_bdf(&raw) {
            Some(bdf) => all
                .iter()
                .find(|c| (c.seg, c.bus, c.dev, c.fun) == bdf)
                .map(|c| alloc::vec![*c])
                .unwrap_or_default(),
            None => alloc::vec::Vec::new(),
        },
    }
}

/// Resolve the PCI Express capability offset for diagnostics. The walk is
/// authoritative; there is no blind 0x78 fallback.
#[cfg(feature = "diag")]
pub fn pcie_cap_or_measured(gpu: &PciIo) -> Option<u8> {
    match gpu.pcie_cap() {
        Some(c) => {
            if c != 0x78 {
                info!("PCIe cap located at {c:#04x} (not the measured 0x78) - FLR uses the walked offset");
            }
            Some(c)
        }
        None => {
            info!("PCIe cap walk found nothing (no cap list?) - refusing blind 0x78 fallback");
            None
        }
    }
}

/// Validate a PCIe capability for an FLR. The cap must be reachable by the
/// capability-list walk and DEVCAP must advertise Function-Level Reset
/// (bit 28). No blind 0x78 fallback and no "warn and continue": an
/// unverifiable FLR must not be represented as a reset.
#[cfg(feature = "diag")]
pub fn flr_pcie_cap(gpu: &PciIo) -> Result<u8, &'static str> {
    let Some(pcie) = gpu.pcie_cap() else {
        return Err("PCIe capability walk failed (no blind 0x78 fallback)");
    };
    if !(0x40..=0xf4).contains(&pcie) {
        return Err("PCIe capability offset outside standard config space");
    }
    let devcap = gpu.config_read_u32(pcie as u32 + 0x04);
    if devcap == 0xffff_ffff || devcap == 0 {
        return Err("PCIe DEVCAP unreadable");
    }
    if devcap & (1 << 28) == 0 {
        return Err("PCIe DEVCAP does not advertise FLR (bit 28 clear)");
    }
    info!("FLR: PCIe cap @{pcie:#04x} DEVCAP={devcap:#010x} advertises FLR");
    Ok(pcie)
}

/// Logs the GPU's command, status and device control, then the IDs, command,
/// status, bus numbers and bridge control of every PCI bridge. Read-only.
#[cfg(feature = "diag")]
pub fn log_dma_path(tag: &str, gpu: &PciIo) {
    // PCIe cap from the capability walk: Device Control lives at +0x08.
    let pcie = pcie_cap_or_measured(gpu);
    let (cap_desc, devctl) = match pcie {
        Some(c) => (alloc::format!("{c:#04x}"), gpu.config_read_u16(c as u32 + 0x08)),
        None => (alloc::string::String::from("none"), 0xffff),
    };
    info!(
        "DMA-PATH[{tag}]: gpu loc={:?} command={:#06x} status={:#06x} devctl={:#06x} (cap {cap_desc})",
        gpu.get_location(),
        gpu.config_read_u16(0x04),
        gpu.config_read_u16(0x06),
        devctl
    );
    let Ok(handles) = boot::locate_handle_buffer(SearchType::ByProtocol(&PciIo::GUID)) else {
        info!("DMA-PATH[{tag}]: locate_handle_buffer failed");
        return;
    };
    for handle in handles.iter() {
        // Safety: GetProtocol performs no driver binding (same as enumerate()).
        let Ok(pci) = (unsafe {
            boot::open_protocol::<PciIo>(
                OpenProtocolParams { handle: *handle, agent: boot::image_handle(), controller: None },
                OpenProtocolAttributes::GetProtocol,
            )
        }) else {
            continue;
        };
        if pci.config_read_u16(0x00) == 0xffff || pci.config_read_u8(0x0e) & 0x7f != 0x01 {
            continue;
        }
        let loc = pci.get_location();
        let buses = pci.config_read_u32(0x18);
        info!(
            "DMA-PATH[{tag}]: bridge {:04x}:{:04x} loc={loc:?} command={:#06x} status={:#06x} pri/sec/sub={}/{}/{} bridgectl={:#06x}",
            pci.config_read_u16(0x00),
            pci.config_read_u16(0x02),
            pci.config_read_u16(0x04),
            pci.config_read_u16(0x06),
            buses & 0xff,
            buses >> 8 & 0xff,
            buses >> 16 & 0xff,
            pci.config_read_u16(0x3e)
        );
    }
}

/// Read-only handoff-time PCI snapshot (issue #61 ask #2): GPU config
/// header, capability walk (PCIe DevCtl/LnkCtl + MSI enable), and - via
/// [`diag_bridge_routing`] - every bridge's Command / Bridge Control (VGA
/// routing bits). Runs after the FLR/verify phase and before the reconnect,
/// so the log pairs directly with the Windows-side pnputil dump of the same
/// boot: a resource-class delta between the two pinpoints which side
/// changed what. The bridge half is snapshotted again after the restore
/// (`HANDOFF-VGA-FINAL`), because this point still precedes it.
#[cfg(feature = "diag")]
pub fn diag_handoff_pci(gpu: &PciIo) {
    info!(
        "HANDOFF-PCI gpu cfg00-1f: {:08x} {:08x} {:08x} {:08x} {:08x} {:08x} {:08x} {:08x}",
        gpu.config_read_u32(0x00),
        gpu.config_read_u32(0x04),
        gpu.config_read_u32(0x08),
        gpu.config_read_u32(0x0c),
        gpu.config_read_u32(0x10),
        gpu.config_read_u32(0x14),
        gpu.config_read_u32(0x18),
        gpu.config_read_u32(0x1c),
    );
    info!(
        "HANDOFF-PCI gpu cfg20-3f: {:08x} {:08x} {:08x} {:08x} {:08x} {:08x} {:08x} {:08x}",
        gpu.config_read_u32(0x20),
        gpu.config_read_u32(0x24),
        gpu.config_read_u32(0x28),
        gpu.config_read_u32(0x2c),
        gpu.config_read_u32(0x30),
        gpu.config_read_u32(0x34),
        gpu.config_read_u32(0x38),
        gpu.config_read_u32(0x3c),
    );
    // Capability walk from the 0x34 pointer; PCIe (0x10) and MSI (0x05)
    // get field decodes, anything else is listed by id. Bounded so a
    // poisoned pointer cannot loop.
    let mut ptr = gpu.config_read_u8(0x34) as u32;
    for _ in 0..16 {
        if ptr == 0 || ptr >= 0xff {
            break;
        }
        let id = gpu.config_read_u8(ptr);
        let next = gpu.config_read_u8(ptr + 1) as u32;
        match id {
            0x10 => info!(
                "HANDOFF-PCI cap PCIe@{ptr:#04x}: devcap={:#06x} devctl={:#06x} devsta={:#06x} lnkcap={:#08x} lnkctl={:#06x} lnksta={:#06x}",
                gpu.config_read_u16(ptr + 4),
                gpu.config_read_u16(ptr + 8),
                gpu.config_read_u16(ptr + 0xa),
                gpu.config_read_u32(ptr + 0xc),
                gpu.config_read_u16(ptr + 0x10),
                gpu.config_read_u16(ptr + 0x12),
            ),
            0x05 => info!(
                "HANDOFF-PCI cap MSI@{ptr:#04x}: mc={:#06x}",
                gpu.config_read_u16(ptr + 2)
            ),
            other => info!("HANDOFF-PCI cap id={other:#04x}@{ptr:#04x}"),
        }
        ptr = next;
    }
    diag_bridge_routing("HANDOFF-PCI");
}

/// Decode a device path into the anchor the dump cares about: every PCI
/// node folded into the last seen `seg:bus:dev.fn`, plus flags for a UART
/// (serial) node and any text-ish tail (file nodes). Deliberately bounded -
/// a poisoned node length must not loop.
fn dp_anchor(path: &[u8]) -> (Option<(usize, usize, usize)>, bool) {
    let mut seg = 0usize;
    let mut pci = None;
    let mut uart = false;
    let mut i = 0usize;
    for _ in 0..64 {
        if i + 4 > path.len() {
            break;
        }
        let (ty, sub) = (path[i], path[i + 1]);
        let len = u16::from_le_bytes([path[i + 2], path[i + 3]]) as usize;
        if len < 4 || i + len > path.len() {
            break;
        }
        match (ty, sub) {
            // Type 01 = Hardware, subtype 01 = PCI: fun, dev (bus is not in
            // the path; the segment comes from the PciRoot node).
            (0x01, 0x01) if len >= 6 => {
                let (fun, dev) = (path[i + 4] as usize, path[i + 5] as usize);
                pci = Some((seg, dev, fun));
            }
            // Type 03 = Messaging, subtype 0A = UART (serial console).
            (0x03, 0x0a) => uart = true,
            // PciRoot carries the segment (u32) as its UID.
            (0x01, 0x02) if len >= 8 => {
                seg = u32::from_le_bytes([path[i + 4], path[i + 5], path[i + 6], path[i + 7]]) as usize;
            }
            _ => {}
        }
        i += len;
    }
    (pci, uart)
}

/// Read-only device path bytes of a handle (`GetProtocol` on the
/// DevicePath protocol; same technique as the chainload fingerprint).
fn handle_devpath(handle: uefi::Handle) -> Option<alloc::vec::Vec<u8>> {
    let dp = unsafe {
        boot::open_protocol::<uefi::proto::device_path::DevicePath>(
            OpenProtocolParams { handle, agent: boot::image_handle(), controller: None },
            OpenProtocolAttributes::GetProtocol,
        )
    }
    .ok()?;
    Some(dp.as_bytes().to_vec())
}

/// Hex prefix of a device path (bounded; the tail beyond 64 bytes is
/// implied by the decoded anchor).
fn dp_hex(path: &[u8]) -> alloc::string::String {
    use core::fmt::Write as _;
    let mut s = alloc::string::String::new();
    for b in path.iter().take(64) {
        let _ = write!(s, "{b:02x}");
    }
    let _ = write!(s, "{}", if path.len() > 64 { "..." } else { "" });
    s
}

/// Identify the PCI device behind a device-path anchor by scanning the
/// PciIo handle set for the same location (the console handle itself does
/// not necessarily carry PciIo). Read-only.
fn anchor_identity(anchor: Option<(usize, usize, usize)>) -> alloc::string::String {
    use core::fmt::Write as _;
    let Some((seg, dev, fun)) = anchor else {
        return "no PCI node".into();
    };
    let Ok(handles) = boot::locate_handle_buffer(SearchType::ByProtocol(&PciIo::GUID)) else {
        return alloc::format!("{seg:04x}:?:{dev:02x}.{fun} (scan failed)");
    };
    for handle in handles.iter() {
        let Ok(pci) = (unsafe {
            boot::open_protocol::<PciIo>(
                OpenProtocolParams { handle: *handle, agent: boot::image_handle(), controller: None },
                OpenProtocolAttributes::GetProtocol,
            )
        }) else {
            continue;
        };
        // Device/fn are unique inside a segment; the bus is not in the path.
        let Some((pseg, bus, pdev, pfun)) = pci.get_location() else {
            continue;
        };
        if (pseg, pdev, pfun) != (seg, dev, fun) {
            continue;
        }
        let vd = pci.config_read_u32(0x00);
        let mut s = alloc::format!("{pseg:04x}:{bus:02x}:{pdev:02x}.{pfun} = {:04x}:{:04x}", vd & 0xffff, vd >> 16);
        if vd & 0xffff == u32::from(NVIDIA_VENDOR_ID) {
            let _ = write!(s, " (NVIDIA GPU)");
        }
        return s;
    }
    alloc::format!("{seg:04x}:?:{dev:02x}.{fun} (no PciIo handle)")
}

/// #122/#170 diag: who owns the boot console. The detach destroys exactly
/// this stack; the dump names its anchor device so a GPU-anchored GOP
/// console can be told apart from a VGA/UART one before any disconnect.
pub fn diag_console_identity() {
    let st = uefi::table::system_table_raw();
    let Some(st) = st else {
        info!("DIAG-CONSOLE: no system table");
        return;
    };
    let st = unsafe { st.as_ref() };
    for (label, raw) in [("OUT", st.stdout_handle), ("IN", st.stdin_handle)] {
        let Some(handle) = (unsafe { uefi::Handle::from_ptr(raw) }) else {
            info!("DIAG-CONSOLE-{label}: handle null (no console)");
            continue;
        };
        match handle_devpath(handle) {
            Some(path) => {
                let (anchor, uart) = dp_anchor(&path);
                info!(
                    "DIAG-CONSOLE-{label}: handle {:?} uart={} anchor={} dp={}",
                    handle,
                    uart,
                    anchor_identity(anchor),
                    dp_hex(&path)
                );
            }
            None => info!("DIAG-CONSOLE-{label}: handle {:?} has no device path", handle),
        }
    }
}

/// #122/#170 diag: the USB controller hosting our boot volume. The 8-series
/// PCH offers EHCI #1 (0:1d.0) / EHCI #2 (0:1a.0) and xHCI (0:14.0); the
/// port routing is decided by `xUSB2PR`, so "rear USB2 port" alone does not
/// prove an EHCI path - this dump does.
pub fn diag_boot_volume_controller() {
    let image = boot::image_handle();
    let Ok(loaded) = (unsafe {
        boot::open_protocol::<uefi::proto::loaded_image::LoadedImage>(
            OpenProtocolParams { handle: image, agent: image, controller: None },
            OpenProtocolAttributes::GetProtocol,
        )
    }) else {
        info!("DIAG-BOOTVOL: LoadedImage unavailable");
        return;
    };
    let Some(dev) = loaded.device() else {
        info!("DIAG-BOOTVOL: no device handle");
        return;
    };
    match handle_devpath(dev) {
        Some(path) => {
            let (anchor, uart) = dp_anchor(&path);
            info!(
                "DIAG-BOOTVOL: device {:?} uart={} anchor={} dp={}",
                dev,
                uart,
                anchor_identity(anchor),
                dp_hex(&path)
            );
        }
        None => info!("DIAG-BOOTVOL: device {:?} has no device path", dev),
    }
}

/// Every bridge's Command / Bridge Control (VGA routing bits), under a
/// caller-supplied tag. Read-only, no driver binding. Two call sites are
/// wanted (issue #165): the snapshot above runs BEFORE the console
/// rebuild, so on its own it can only show the detach-time intermediate
/// routing (the claim's Set(0x0007) drops the VGA bits) - the FINAL
/// snapshot after the handoff restore records the bits Windows actually
/// inherits.
#[cfg(feature = "diag")]
pub fn diag_bridge_routing(tag: &str) {
    let Ok(handles) = boot::locate_handle_buffer(SearchType::ByProtocol(&PciIo::GUID)) else {
        info!("{tag} bridge scan: locate_handle_buffer failed");
        return;
    };
    for handle in handles.iter() {
        // Safety: GetProtocol performs no driver binding (same as log_dma_path).
        let Ok(pci) = (unsafe {
            boot::open_protocol::<PciIo>(
                OpenProtocolParams { handle: *handle, agent: boot::image_handle(), controller: None },
                OpenProtocolAttributes::GetProtocol,
            )
        }) else {
            continue;
        };
        if pci.config_read_u16(0x00) == 0xffff || pci.config_read_u8(0x0e) & 0x7f != 0x01 {
            continue;
        }
        let loc = pci.get_location();
        info!(
            "{tag} bridge {loc:?} cmd={:#06x} bridgectl={:#06x}",
            pci.config_read_u16(0x04),
            pci.config_read_u16(0x3e)
        );
    }
}

/// Bus-master guard for the PCI bridges between the root complex and the GPU.
///
/// `enable` sets COMMAND bit 2 (bus master) on every PCI-to-PCI bridge in the
/// GPU's segment whose secondary..subordinate range contains the GPU's bus,
/// only where the bit is clear, and records the bridges whose readback shows it
/// set.
///
/// Release is EXPLICIT (`release`), not an implicit `Drop`, and it is an
/// ORDERING guarantee rather than an abandonment. The guard lives in the
/// caller's slot (`run_transaction`'s `bridge_slot` parameter): armed
/// mid-transaction (before the booter fires - PR #87 / booter 0x89 family),
/// released on the clean success tail, and on a failure return handed back
/// still armed to `tx_one_card`, which releases it only AFTER its
/// `emergency_flr`. That ordering is the whole point: an implicit `Drop`
/// would fire at the failure-return site itself, clearing bus-master while
/// SEC2 may still have DMA in flight through these exact bridges (clearing
/// under a live transfer is itself an uncontrolled write to a card whose
/// state is no longer trusted), while never releasing at all would carry our
/// bus-master bits across the handoff into Windows (dirty-BME shape,
/// known-pit #3/#9). Post-FLR the GPU function is reset, nothing can be in
/// flight, and clearing is exactly as safe as on the success tail. The one
/// path that never releases is the opt-in `\tx-stop-on-failure.txt` STOP:
/// the machine halts for a full power cycle with the bridges untouched.
#[cfg(feature = "diag")]
pub struct BridgeMaster {
    /// (bridge handle, location for logs) of every bridge this guard enabled.
    enabled: alloc::vec::Vec<(uefi::Handle, Option<(usize, usize, usize, usize)>)>,
    /// Bridges enabled through raw PciRootBridgeIo config (hidden root port
    /// on the raw fallback path, issue #541): (seg, bus, dev, fun).
    raw_enabled: alloc::vec::Vec<(usize, usize, usize, usize)>,
}

#[cfg(feature = "diag")]
impl BridgeMaster {
    pub fn enable(gpu: &PciIo) -> BridgeMaster {
        let mut enabled = alloc::vec::Vec::new();
        let mut raw_enabled = alloc::vec::Vec::new();
        let Some((gpu_seg, gpu_bus, _, _)) = gpu.get_location() else {
            info!("BRIDGE-BME: GPU location unavailable - not touching any bridge");
            return BridgeMaster { enabled, raw_enabled };
        };
        let mut covered_visible = false;
        match boot::locate_handle_buffer(SearchType::ByProtocol(&PciIo::GUID)) {
            Ok(handles) => {
                for handle in handles.iter() {
                    // Safety: GetProtocol performs no driver binding (same as enumerate()).
                    let Ok(pci) = (unsafe {
                        boot::open_protocol::<PciIo>(
                            OpenProtocolParams { handle: *handle, agent: boot::image_handle(), controller: None },
                            OpenProtocolAttributes::GetProtocol,
                        )
                    }) else {
                        continue;
                    };
                    if pci.config_read_u16(0x00) == 0xffff || pci.config_read_u8(0x0e) & 0x7f != 0x01 {
                        continue;
                    }
                    let loc = pci.get_location();
                    if loc.map(|(seg, _, _, _)| seg) != Some(gpu_seg) {
                        continue;
                    }
                    let buses = pci.config_read_u32(0x18);
                    let (sec, sub) = ((buses >> 8 & 0xff) as usize, (buses >> 16 & 0xff) as usize);
                    if gpu_bus < sec || gpu_bus > sub {
                        continue;
                    }
                    covered_visible = true;
                    let before = pci.config_read_u16(0x04);
                    if before & 0x4 != 0 {
                        info!("BRIDGE-BME: {loc:?} already has bus master (command={before:#06x})");
                        continue;
                    }
                    pci.cfg_write_u16(0x04, before | 0x4);
                    let after = pci.config_read_u16(0x04);
                    info!("BRIDGE-BME: {loc:?} command {before:#06x} -> {after:#06x}");
                    if after & 0x4 != 0 {
                        enabled.push((*handle, loc));
                    }
                }
            }
            Err(_) => info!("BRIDGE-BME: locate_handle_buffer failed - trying raw-config bridge scan"),
        }
        if !covered_visible {
            // The upstream root port may be hidden from the PciIo handle table
            // (#541): find it through raw config using the same bus-range rule.
            let parents = crate::raw_pci::find_parent_bridges(gpu_seg, gpu_bus as u8);
            if parents.is_empty() {
                info!(
                    "BRIDGE-BME: no visible or raw-config bridge covers GPU bus {gpu_bus} (segment {gpu_seg})"
                );
            }
            for (pseg, pbus, pdev, pfun) in parents {
                let loc = (pseg, pbus, pdev, pfun);
                match crate::raw_pci::raw_set_bridge_bme(
                    pseg,
                    pbus as u8,
                    pdev as u8,
                    pfun as u8,
                    true,
                ) {
                    Some((before, after)) => {
                        if before & 0x4 != 0 {
                            info!(
                                "BRIDGE-BME-RAW: {loc:?} already has bus master (command={before:#06x})"
                            );
                        } else {
                            info!(
                                "BRIDGE-BME-RAW: {loc:?} command {before:#06x} -> {after:#06x}"
                            );
                            if after & 0x4 != 0 {
                                raw_enabled.push((pseg, pbus, pdev, pfun));
                            }
                        }
                    }
                    None => info!("BRIDGE-BME-RAW: {loc:?} config read/write failed - not enabled"),
                }
            }
        }
        BridgeMaster { enabled, raw_enabled }
    }

    /// Clear bit 2 again on exactly the bridges `enable` set it on. Call
    /// ONLY where the GPU cannot have DMA in flight through those bridges:
    /// the clean success tail, or AFTER a completed emergency FLR on the
    /// failure path (see the struct doc comment). Never from the failure
    /// site itself, and never on the opt-in STOP path. Idempotent (a second
    /// call finds `enabled` already drained and does nothing).
    pub fn release(&mut self) {
        for (seg, bus, dev, fun) in self.raw_enabled.drain(..) {
            let loc = (seg, bus, dev, fun);
            match crate::raw_pci::raw_set_bridge_bme(
                seg,
                bus as u8,
                dev as u8,
                fun as u8,
                false,
            ) {
                Some((before, after)) => info!(
                    "BRIDGE-BME-RAW: restored {loc:?} command {before:#06x} -> {after:#06x}"
                ),
                None => info!("BRIDGE-BME-RAW: restore {loc:?}: raw config access failed"),
            }
        }
        for (handle, loc) in self.enabled.drain(..) {
            // Safety: GetProtocol performs no driver binding.
            let Ok(pci) = (unsafe {
                boot::open_protocol::<PciIo>(
                    OpenProtocolParams { handle, agent: boot::image_handle(), controller: None },
                    OpenProtocolAttributes::GetProtocol,
                )
            }) else {
                info!("BRIDGE-BME: restore {loc:?}: protocol gone");
                continue;
            };
            let now = pci.config_read_u16(0x04);
            pci.cfg_write_u16(0x04, now & !0x4);
            info!("BRIDGE-BME: restored {loc:?} command {now:#06x} -> {:#06x}", pci.config_read_u16(0x04));
        }
    }
}

fn describe_nvidia(pci: &PciIo, seg: usize, bus: usize, dev: usize, fun: usize, device: u16) {
    info!(
        "NVIDIA {} {:04x}:{:02x}:{:02x}.{} device {:04x}",
        if fun == 0 { "GPU?" } else { "fn" },
        seg, bus, dev, fun, device
    );
    let header_type = pci.config_read_u8(0x0e) & 0x7f;
    if header_type != 0x00 {
        info!("  header type {:#x}: not type 0, skip caps walk", header_type);
        return;
    }

    // BARs as programmed by firmware (read-only report; no size probing).
    let mut i = 0u32;
    while i < 6 {
        let lo_off = 0x10 + 4 * i;
        let lo = pci.config_read_u32(lo_off);
        if lo == 0 {
            i += 1;
            continue;
        }
        let is_mem = lo & 1 == 0;
        if is_mem && (lo >> 1 & 3) == 2 {
            // 64-bit BAR: consumes this and the next slot
            let hi = pci.config_read_u32(lo_off + 4);
            info!("  BAR{} 64-bit mem base {:#010x}{:08x}", i, hi, lo & !0xf);
            i += 2;
        } else if is_mem {
            info!("  BAR{} 32-bit mem base {:#010x}", i, lo & !0xf);
            i += 1;
        } else {
            info!("  BAR{} io base {:#06x}", i, lo & !3);
            i += 1;
        }
    }

    // Legacy capability list at 0x34.
    let status = pci.config_read_u16(0x06);
    if status & 0x10 == 0 {
        info!("  no capability list");
    } else {
        let mut cap_ptr = pci.config_read_u8(0x34) & 0xfc;
        // Bounded: a malformed or self-referential chain must not hang the app
        // before the transaction even starts (no log line, no chain-load).
        let mut cap_guard = 0u32;
        while cap_ptr != 0 && cap_guard < 48 {
            cap_guard += 1;
            let cap_id = pci.config_read_u8(cap_ptr.into());
            match cap_id {
                0x10 => {
                    let devcap = pci.config_read_u32(cap_ptr as u32 + 0x04);
                    let link_cap = pci.config_read_u32(cap_ptr as u32 + 0x0c);
                    info!(
                        "  PCIe cap @{:#04x}: DEVCAP {:#010x} (FLR {}) LINKCAP {:#010x}",
                        cap_ptr,
                        devcap,
                        if devcap & (1 << 28) != 0 { "yes" } else { "no" },
                        link_cap
                    );
                }
                other => {
                    info!("  cap {:#04x} @{:#04x}", other, cap_ptr);
                }
            }
            cap_ptr = pci.config_read_u8(cap_ptr as u32 + 1);
        }
    }

    // Extended capability list at 0x100 (ReBAR lives here).
    let mut off: u32 = 0x100;
    let mut ext_guard = 0u32;
    loop {
        // Extended capabilities live at 0x100+, but the list is NOT ordered by
        // offset: a field-measured AD106 chain goes 0x100 -> 0x250 -> 0x258 ->
        // 0x128 -> ... (backwards at 0x258 -> 0x128). Only the terminator, a
        // pointer below 0x100, and the iteration cap below bound this walk.
        ext_guard += 1;
        if ext_guard > 256 {
            info!("  ext cap walk stopped after 256 entries (malformed list)");
            break;
        }
        let hdr = pci.config_read_u32(off);
        let id = (hdr & 0xffff) as u16;
        if id == 0x0000 {
            break; // list terminator
        }
        let next = ((hdr >> 20) & 0xfff) as u32;
        match id {
            0x0015 => {
                // Layout per PCIe spec as decoded by Linux and ReBarUEFI
                // (both field-proven): a chain of {CAP, CTRL} 8-byte pairs
                // at +4/+8. The first pair's CTRL[7:5] holds the resizable
                // BAR count; per pair, CTRL[2:0] = BAR index, CTRL[12:8] =
                // current size (1 MiB << n), CAP = supported-sizes bitmap
                // (bit n raw = 2^n MB, mask 0x00FFFFF0). The M0-era decode
                // read the count from CAP bits[4:0] and the size from the
                // next pair's CAP - both wrong; corrected against
                // ReBarUEFI (reference/ReBarUEFI, ReBar.c).
                let first_ctrl = pci.config_read_u32(off + 8);
                let n_bars = (first_ctrl >> 5) & 0x7;
                info!("  ReBAR cap @{:#06x}: {} resizable BAR(s)", off, n_bars);
                for b in 0..n_bars as u32 {
                    let cap = pci.config_read_u32(off + 4 + 8 * b);
                    let ctrl = pci.config_read_u32(off + 8 + 8 * b);
                    let size_idx = (ctrl >> 8) & 0x1f;
                    let mut supported = alloc::string::String::new();
                    for bit in (4..=23).rev() {
                        if cap & (1 << bit) != 0 {
                            if !supported.is_empty() {
                                supported.push('/');
                            }
                            // raw bit (n+4) = 2^n MiB (linux bytes_to_size =
                            // log2(bytes) - 20); CTRL[12:8] size_idx likewise
                            let mib = 1u64 << (bit - 4);
                            if mib >= 1024 {
                                supported.push_str(&alloc::format!("{}G", mib / 1024));
                            } else {
                                supported.push_str(&alloc::format!("{}M", mib));
                            }
                        }
                    }
                    info!(
                        "    BAR{} supported [{}] current {} MiB (size_idx {}, ctrl {:#010x} cap {:#010x})",
                        ctrl & 0x7,
                        supported,
                        1u64 << size_idx,
                        size_idx,
                        ctrl,
                        cap
                    );
                }
            }
            other => info!("  ext cap {:#06x} @{:#06x}", other, off),
        }
        // Extended capability chains are NOT ordered by offset - a PCIe list
        // may point backwards. Field-measured on an AD106 the full chain is
        //   0x100 -> 0x250 -> 0x258 -> 0x128 -> 0x420 -> 0x600 -> 0x900 ->
        //   0xbb0 -> 0xc1c -> 0xd00 -> 0xe00 -> 0
        // (the backwards step is 0x258 -> 0x128; an earlier note here showed a
        // truncated chain that appeared to terminate at 0x420). A monotonicity
        // check therefore truncates a valid list, so only the terminator and a
        // malformed below-0x100 pointer end the walk; the iteration cap above
        // is what bounds a cyclic one.
        if next == 0 || next < 0x100 {
            break;
        }
        off = next;
    }
}
