//! Raw PciRootBridgeIo fallback backend (issue #541).
//!
//! Some hybrid laptop firmware hides the dGPU display function (and its
//! upstream root port) from the UEFI PciIo handle database while leaving the
//! same GPU's auxiliary functions on the same bus/device enumerated. The
//! hardware config space of the hidden function is still reachable through
//! the covering `EFI_PCI_ROOT_BRIDGE_IO_PROTOCOL`, and its BARs are reachable
//! through the root bridge's memory-space accessors.
//!
//! This module builds a synthetic `PciIoRaw` vtable around those root-bridge
//! calls (never installed as a UEFI protocol handle) so existing transaction
//! code can operate through the same `PciIo` wrapper. Configuration and BAR
//! access follow the same feature split as the firmware-backed paths:
//! read-only builds carry read access only; write/DMA paths compile under the
//! `diag` feature (and the transaction itself under `tx`).

use alloc::vec::Vec;
use core::ffi::c_void;
#[cfg(feature = "diag")]
use uefi::mem::memory_map::MemoryMap as _;
use log::info;
use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams, SearchType};
use uefi::proto::pci::configuration::ResourceRangeType;
use uefi::proto::pci::root_bridge::PciRootBridgeIo;
use uefi::proto::pci::PciIoAddress;
use uefi::{Identify, Status};
use uefi_raw::protocol::pci::root_bridge::{
    PciRootBridgeIoProtocol, PciRootBridgeIoProtocolWidth,
};

use crate::pci::{
    CfgAccess, MemAccess, PciIo, PciIoRaw, PciWidth,
};

const PCI_VENDOR_NVIDIA: u16 = 0x10de;

fn width_raw(w: PciWidth) -> PciRootBridgeIoProtocolWidth {
    match w {
        PciWidth::Uint8 => PciRootBridgeIoProtocolWidth::UINT8,
        PciWidth::Uint16 => PciRootBridgeIoProtocolWidth::UINT16,
        PciWidth::Uint32 => PciRootBridgeIoProtocolWidth::UINT32,
        PciWidth::Uint64 => PciRootBridgeIoProtocolWidth::UINT64,
    }
}

fn config_address(bus: u8, dev: u8, fun: u8, offset: u32) -> u64 {
    let addr = if offset <= 0xff {
        PciIoAddress::new(bus, dev, fun).with_register(offset as u8)
    } else {
        PciIoAddress::new(bus, dev, fun).with_extended_register(offset)
    };
    u64::from(addr)
}

unsafe fn rb_cfg_read_raw(
    ptr: *mut PciRootBridgeIoProtocol,
    bus: u8,
    dev: u8,
    fun: u8,
    offset: u32,
    width: PciRootBridgeIoProtocolWidth,
    count: usize,
    buffer: *mut c_void,
) -> Status {
    // Safety: caller holds an open PciRootBridgeIo protocol; address/buffer
    // are valid for this call.
    unsafe { ((*ptr).pci.read)(ptr, width, config_address(bus, dev, fun, offset), count, buffer) }
}

#[cfg(feature = "diag")]
unsafe fn rb_cfg_write_raw(
    ptr: *mut PciRootBridgeIoProtocol,
    bus: u8,
    dev: u8,
    fun: u8,
    offset: u32,
    width: PciRootBridgeIoProtocolWidth,
    count: usize,
    buffer: *const c_void,
) -> Status {
    // Safety: as above.
    unsafe { ((*ptr).pci.write)(ptr, width, config_address(bus, dev, fun, offset), count, buffer) }
}

unsafe fn rb_mem_read_raw(
    ptr: *mut PciRootBridgeIoProtocol,
    address: u64,
    width: PciRootBridgeIoProtocolWidth,
    count: usize,
    buffer: *mut c_void,
) -> Status {
    // Safety: caller holds an open PciRootBridgeIo protocol and a valid
    // buffer for `count` units.
    unsafe { ((*ptr).mem.read)(ptr, width, address, count, buffer) }
}

#[cfg(feature = "diag")]
unsafe fn rb_mem_write_raw(
    ptr: *mut PciRootBridgeIoProtocol,
    address: u64,
    width: PciRootBridgeIoProtocolWidth,
    count: usize,
    buffer: *const c_void,
) -> Status {
    // Safety: as above.
    unsafe { ((*ptr).mem.write)(ptr, width, address, count, buffer) }
}

struct RootBridge {
    _guard: boot::ScopedProtocol<PciRootBridgeIo>,
    ptr: *mut PciRootBridgeIoProtocol,
    seg: usize,
    root_bus: u8,
    mem_ranges: Vec<(u64, u64)>,
}

impl RootBridge {
    fn open(seg: usize, bus: u8) -> Option<RootBridge> {
        let handles =
            boot::locate_handle_buffer(SearchType::ByProtocol(&PciRootBridgeIo::GUID)).ok()?;
        let mut seg_count = 0usize;
        for h in handles.iter() {
            if let Ok(p) = unsafe {
                boot::open_protocol::<PciRootBridgeIo>(
                    OpenProtocolParams {
                        handle: *h,
                        agent: boot::image_handle(),
                        controller: None,
                    },
                    OpenProtocolAttributes::GetProtocol,
                )
            } {
                if p.segment_nr() as usize == seg {
                    seg_count += 1;
                }
            }
        }
        if seg_count == 0 {
            return None;
        }
        for h in handles.iter() {
            let guard = match unsafe {
                boot::open_protocol::<PciRootBridgeIo>(
                    OpenProtocolParams {
                        handle: *h,
                        agent: boot::image_handle(),
                        controller: None,
                    },
                    OpenProtocolAttributes::GetProtocol,
                )
            } {
                Ok(g) => g,
                Err(_) => continue,
            };
            if guard.segment_nr() as usize != seg {
                continue;
            }
            let mut bus_ranges: Vec<(u64, u64)> = Vec::new();
            let mut mem_ranges: Vec<(u64, u64)> = Vec::new();
            let mut have_descs = false;
            if let Ok(descs) = guard.configuration() {
                have_descs = true;
                for d in descs.iter() {
                    match d.resource_range_type {
                        ResourceRangeType::Bus => {
                            bus_ranges.push((d.address_min, d.address_max));
                        }
                        ResourceRangeType::Memory if d.address_length > 0 => {
                            let end = d
                                .address_min
                                .saturating_add(d.address_length.saturating_sub(1));
                            mem_ranges.push((d.address_min, end));
                        }
                        _ => {}
                    }
                }
            }
            let covered = bus_ranges
                .iter()
                .any(|&(lo, hi)| (bus as u64) >= lo && (bus as u64) <= hi);
            let allow = covered || (seg_count == 1 && (!have_descs || bus_ranges.is_empty()));
            if !allow {
                continue;
            }
            let root_bus = bus_ranges
                .iter()
                .map(|&(lo, _)| lo.min(0xff) as u8)
                .min()
                .unwrap_or(0);
            let ptr = (&*guard as *const PciRootBridgeIo) as *mut PciRootBridgeIoProtocol;
            return Some(RootBridge {
                _guard: guard,
                ptr,
                seg,
                root_bus,
                mem_ranges,
            });
        }
        None
    }

    fn cfg_read_u16(&self, bus: u8, dev: u8, fun: u8, offset: u32) -> Option<u16> {
        let mut v = 0u16;
        let st = unsafe {
            rb_cfg_read_raw(
                self.ptr,
                bus,
                dev,
                fun,
                offset,
                PciRootBridgeIoProtocolWidth::UINT16,
                1,
                &mut v as *mut _ as *mut c_void,
            )
        };
        (st == Status::SUCCESS).then_some(v)
    }

    fn cfg_read_u32(&self, bus: u8, dev: u8, fun: u8, offset: u32) -> Option<u32> {
        let mut v = 0u32;
        let st = unsafe {
            rb_cfg_read_raw(
                self.ptr,
                bus,
                dev,
                fun,
                offset,
                PciRootBridgeIoProtocolWidth::UINT32,
                1,
                &mut v as *mut _ as *mut c_void,
            )
        };
        (st == Status::SUCCESS).then_some(v)
    }

    #[cfg(feature = "diag")]
    fn cfg_write_u16(&self, bus: u8, dev: u8, fun: u8, offset: u32, v: u16) -> Status {
        unsafe {
            rb_cfg_write_raw(
                self.ptr,
                bus,
                dev,
                fun,
                offset,
                PciRootBridgeIoProtocolWidth::UINT16,
                1,
                &v as *const _ as *const c_void,
            )
        }
    }

    fn mem_read(
        &self,
        address: u64,
        width: PciRootBridgeIoProtocolWidth,
        count: usize,
        buffer: *mut c_void,
    ) -> Status {
        if count == 0 {
            return Status::SUCCESS;
        }
        let unit = match width {
            PciRootBridgeIoProtocolWidth::UINT8 => 1usize,
            PciRootBridgeIoProtocolWidth::UINT16 => 2usize,
            PciRootBridgeIoProtocolWidth::UINT32 => 4usize,
            PciRootBridgeIoProtocolWidth::UINT64 => 8usize,
            _ => return Status::INVALID_PARAMETER,
        };
        const MAX_UNITS: usize = 0x4000;
        let mut done = 0usize;
        while done < count {
            let n = core::cmp::min(MAX_UNITS, count - done);
            let addr = match address.checked_add((done * unit) as u64) {
                Some(a) => a,
                None => return Status::INVALID_PARAMETER,
            };
            let buf = unsafe { (buffer as *mut u8).add(done * unit).cast::<c_void>() };
            let st = unsafe { rb_mem_read_raw(self.ptr, addr, width, n, buf) };
            if st != Status::SUCCESS {
                return st;
            }
            done += n;
        }
        Status::SUCCESS
    }

    #[cfg(feature = "diag")]
    fn mem_write(
        &self,
        address: u64,
        width: PciRootBridgeIoProtocolWidth,
        count: usize,
        buffer: *const c_void,
    ) -> Status {
        if count == 0 {
            return Status::SUCCESS;
        }
        let unit = match width {
            PciRootBridgeIoProtocolWidth::UINT8 => 1usize,
            PciRootBridgeIoProtocolWidth::UINT16 => 2usize,
            PciRootBridgeIoProtocolWidth::UINT32 => 4usize,
            PciRootBridgeIoProtocolWidth::UINT64 => 8usize,
            _ => return Status::INVALID_PARAMETER,
        };
        const MAX_UNITS: usize = 0x4000;
        let mut done = 0usize;
        while done < count {
            let n = core::cmp::min(MAX_UNITS, count - done);
            let addr = match address.checked_add((done * unit) as u64) {
                Some(a) => a,
                None => return Status::INVALID_PARAMETER,
            };
            let buf = unsafe { (buffer as *const u8).add(done * unit).cast::<c_void>() };
            let st = unsafe { rb_mem_write_raw(self.ptr, addr, width, n, buf) };
            if st != Status::SUCCESS {
                return st;
            }
            done += n;
        }
        Status::SUCCESS
    }
}

/// Logical BAR decode from the 16-dword config snapshot (config 0x10..0x24).
/// Mirrors EDK2 PciParseBar's logical-index walk: a 64-bit memory BAR consumes
/// two config dwords for one logical index; I/O and empty slots consume one.
#[derive(Clone, Copy)]
struct Bars {
    base: [u64; 6],
    memory: [bool; 6],
}

fn parse_bars(cfg: &[u32; 16]) -> Bars {
    let mut base = [0u64; 6];
    let mut memory = [false; 6];
    let mut slot = 4usize; // config dword 0x10
    let mut i = 0usize;
    while i < 6 && slot < 10 {
        let lo = cfg[slot];
        if lo & 1 == 1 {
            slot += 1;
            i += 1;
            continue;
        }
        let kind = (lo >> 1) & 0x3;
        if kind == 2 && slot + 1 < 10 {
            let hi = cfg[slot + 1];
            let addr = ((hi as u64) << 32) | ((lo & !0xF) as u64);
            base[i] = addr;
            memory[i] = addr != 0;
            slot += 2;
        } else {
            let addr = (lo & !0xF) as u64;
            base[i] = addr;
            memory[i] = kind == 0 && addr != 0;
            slot += 1;
        }
        i += 1;
    }
    Bars { base, memory }
}

fn config_snapshot(rb: &RootBridge, bus: u8, dev: u8, fun: u8) -> Option<[u32; 16]> {
    let mut cfg = [0u32; 16];
    for (i, slot) in cfg.iter_mut().enumerate() {
        *slot = rb.cfg_read_u32(bus, dev, fun, (i * 4) as u32)?;
    }
    Some(cfg)
}

fn bar0_valid(rb: &RootBridge, base: u64) -> Result<(), &'static str> {
    if base == 0 || base == 0xffff_ffff || base == u64::MAX {
        return Err("BAR0 unassigned/poison");
    }
    if base & 0xf != 0 {
        return Err("BAR0 misaligned");
    }
    if !rb.mem_ranges.is_empty()
        && !rb
            .mem_ranges
            .iter()
            .any(|&(lo, hi)| base >= lo && base <= hi)
    {
        return Err("BAR0 outside root-bridge memory aperture");
    }
    Ok(())
}

#[repr(C)]
pub(crate) struct RawPci {
    /// Must stay first: vtable `this` points here and is cast back to RawPci.
    raw: PciIoRaw,
    rb: RootBridge,
    seg: usize,
    bus: usize,
    dev: usize,
    fun: usize,
    bars: Bars,
    pub(crate) vendor: u16,
    pub(crate) device: u16,
    pub(crate) class_code: u32,
}

const _: () = assert!(core::mem::offset_of!(RawPci, raw) == 0);

impl RawPci {
    pub(crate) fn open(
        seg: usize,
        bus: usize,
        dev: usize,
        fun: usize,
    ) -> Result<RawPci, &'static str> {
        let b = u8::try_from(bus).map_err(|_| "bus out of range")?;
        let d = u8::try_from(dev).map_err(|_| "dev out of range")?;
        let f = u8::try_from(fun).map_err(|_| "fun out of range")?;
        let rb = RootBridge::open(seg, b).ok_or("no covering PciRootBridgeIo")?;
        let cfg = config_snapshot(&rb, b, d, f).ok_or("raw config snapshot read failed")?;
        let vendor = (cfg[0] & 0xffff) as u16;
        let device = (cfg[0] >> 16) as u16;
        if vendor == 0xffff || vendor == 0 {
            return Err("raw config vendor is 0xffff/0x0000");
        }
        let class_code = (cfg[2] >> 8) & 0x00ff_ffff;
        let bars = parse_bars(&cfg);
        if !bars.memory[0] {
            return Err("BAR0 is not a decoded memory BAR");
        }
        bar0_valid(&rb, bars.base[0])?;
        info!(
            "RAW-PCI: opened {:04x}:{:02x}:{:02x}.{} via PciRootBridgeIo (vendor={vendor:04x} device={device:04x} class={class_code:06x} cmd={:#06x} BAR0={:#x} BAR1={:#x})",
            seg,
            b,
            d,
            f,
            cfg[1] & 0xffff,
            bars.base[0],
            bars.base[1]
        );
        let raw = PciIoRaw {
            _poll_mem: core::ptr::null(),
            _poll_io: core::ptr::null(),
            mem: MemAccess { read: raw_mem_read, write: raw_mem_write },
            _io: MemAccess { read: raw_io_stub, write: raw_io_stub },
            pci: CfgAccess { read: raw_cfg_read, write: raw_cfg_write },
            _copy_mem: core::ptr::null(),
            map: raw_map,
            unmap: raw_unmap,
            allocate_buffer: raw_alloc_buffer,
            free_buffer: raw_free_buffer,
            _flush: core::ptr::null(),
            get_location: raw_get_location,
            attributes: raw_attributes,
            get_bar_attributes: raw_get_bar_attributes,
            _set_bar_attributes: core::ptr::null(),
            rom_size: 0,
            rom_image: core::ptr::null(),
        };
        Ok(RawPci {
            raw,
            rb,
            seg,
            bus,
            dev,
            fun,
            bars,
            vendor,
            device,
            class_code,
        })
    }

    /// Borrow this backend through the crate's PciIo wrapper. The wrapper
    /// never registers the synthetic table in the UEFI handle database.
    pub(crate) fn as_pci(&self) -> &PciIo {
        PciIo::from_raw_ref(&self.raw)
    }

    fn base_of(&self, bar: u8) -> Option<u64> {
        let i = bar as usize;
        if i >= 6 || !self.bars.memory[i] || self.bars.base[i] == 0 {
            None
        } else {
            Some(self.bars.base[i])
        }
    }
}

fn raw_from_this<'a>(this: *mut PciIoRaw) -> &'a RawPci {
    // Safety: every vtable call receives the address of RawPci::raw.
    unsafe { &*(this as *const RawPci) }
}

unsafe extern "efiapi" fn raw_io_stub(
    _this: *mut PciIoRaw,
    _width: PciWidth,
    _bar_index: u8,
    _offset: u64,
    _count: usize,
    _buffer: *mut c_void,
) -> Status {
    Status::UNSUPPORTED
}

unsafe extern "efiapi" fn raw_cfg_read(
    this: *mut PciIoRaw,
    width: PciWidth,
    offset: u32,
    count: usize,
    buffer: *mut c_void,
) -> Status {
    let rp = raw_from_this(this);
    let (bus, dev, fun) = match (
        u8::try_from(rp.bus),
        u8::try_from(rp.dev),
        u8::try_from(rp.fun),
    ) {
        (Ok(b), Ok(d), Ok(f)) => (b, d, f),
        _ => return Status::INVALID_PARAMETER,
    };
    unsafe {
        rb_cfg_read_raw(
            rp.rb.ptr,
            bus,
            dev,
            fun,
            offset,
            width_raw(width),
            count,
            buffer,
        )
    }
}

unsafe extern "efiapi" fn raw_cfg_write(
    this: *mut PciIoRaw,
    width: PciWidth,
    offset: u32,
    count: usize,
    buffer: *mut c_void,
) -> Status {
    #[cfg(not(feature = "diag"))]
    {
        let _ = (this, width, offset, count, buffer);
        Status::UNSUPPORTED
    }
    #[cfg(feature = "diag")]
    {
        let rp = raw_from_this(this);
        let (bus, dev, fun) = match (
            u8::try_from(rp.bus),
            u8::try_from(rp.dev),
            u8::try_from(rp.fun),
        ) {
            (Ok(b), Ok(d), Ok(f)) => (b, d, f),
            _ => return Status::INVALID_PARAMETER,
        };
        unsafe {
            rb_cfg_write_raw(
                rp.rb.ptr,
                bus,
                dev,
                fun,
                offset,
                width_raw(width),
                count,
                buffer as *const c_void,
            )
        }
    }
}

unsafe extern "efiapi" fn raw_mem_read(
    this: *mut PciIoRaw,
    width: PciWidth,
    bar_index: u8,
    offset: u64,
    count: usize,
    buffer: *mut c_void,
) -> Status {
    let rp = raw_from_this(this);
    let Some(base) = rp.base_of(bar_index) else {
        return Status::DEVICE_ERROR;
    };
    let Some(address) = base.checked_add(offset) else {
        return Status::INVALID_PARAMETER;
    };
    rp.rb.mem_read(address, width_raw(width), count, buffer)
}

unsafe extern "efiapi" fn raw_mem_write(
    this: *mut PciIoRaw,
    width: PciWidth,
    bar_index: u8,
    offset: u64,
    count: usize,
    buffer: *mut c_void,
) -> Status {
    #[cfg(not(feature = "diag"))]
    {
        let _ = (this, width, bar_index, offset, count, buffer);
        Status::UNSUPPORTED
    }
    #[cfg(feature = "diag")]
    {
        let rp = raw_from_this(this);
        let Some(base) = rp.base_of(bar_index) else {
            return Status::DEVICE_ERROR;
        };
        let Some(address) = base.checked_add(offset) else {
            return Status::INVALID_PARAMETER;
        };
        rp.rb
            .mem_write(address, width_raw(width), count, buffer as *const c_void)
    }
}

unsafe extern "efiapi" fn raw_map(
    _this: *mut PciIoRaw,
    _operation: u32,
    host: *mut c_void,
    bytes: *mut usize,
    device: *mut u64,
    mapping: *mut *mut c_void,
) -> Status {
    #[cfg(not(feature = "diag"))]
    {
        let _ = (host, bytes, device, mapping);
        Status::UNSUPPORTED
    }
    #[cfg(feature = "diag")]
    {
        if host.is_null() || device.is_null() || mapping.is_null() {
            return Status::INVALID_PARAMETER;
        }
        // x86_64 UEFI boot-services memory is identity mapped (same
        // assumption as the existing high-staging allocator).
        unsafe {
            *device = host as u64;
            *mapping = host;
            let _ = bytes;
        }
        Status::SUCCESS
    }
}

unsafe extern "efiapi" fn raw_unmap(_this: *mut PciIoRaw, _mapping: *mut c_void) -> Status {
    #[cfg(not(feature = "diag"))]
    {
        Status::UNSUPPORTED
    }
    #[cfg(feature = "diag")]
    {
        Status::SUCCESS
    }
}

#[cfg(feature = "diag")]
fn alloc_low_pages(pages: usize) -> Option<*mut c_void> {
    let bytes = pages.checked_mul(4096)? as u64;
    let limit = 0x1_0000_0000u64;
    let mmap = boot::memory_map(uefi::mem::memory_map::MemoryType::BOOT_SERVICES_DATA).ok()?;
    let mut tried = 0u32;
    for d in mmap.entries() {
        if d.ty != uefi::mem::memory_map::MemoryType::CONVENTIONAL {
            continue;
        }
        let base = (d.phys_start + 0xFFF) & !0xFFFu64;
        let end = d
            .phys_start
            .saturating_add((d.page_count as u64).saturating_mul(4096))
            .min(limit);
        if end <= base || end - base < bytes {
            continue;
        }
        if let Ok(ptr) = boot::allocate_pages(
            boot::AllocateType::Address(base),
            uefi::mem::memory_map::MemoryType::BOOT_SERVICES_DATA,
            pages,
        ) {
            return Some(ptr.as_ptr().cast());
        }
        tried += 1;
        if tried >= 8 {
            break;
        }
    }
    None
}

unsafe extern "efiapi" fn raw_alloc_buffer(
    _this: *mut PciIoRaw,
    _alloc_type: u32,
    _memory_type: u32,
    pages: usize,
    host: *mut *mut c_void,
    _attributes: u64,
) -> Status {
    #[cfg(not(feature = "diag"))]
    {
        let _ = (pages, host);
        Status::UNSUPPORTED
    }
    #[cfg(feature = "diag")]
    {
        if host.is_null() || pages == 0 {
            return Status::INVALID_PARAMETER;
        }
        if let Some(ptr) = alloc_low_pages(pages) {
            unsafe { *host = ptr };
            return Status::SUCCESS;
        }
        // Last resort: let the firmware place the pages (identity-mapped; may
        // land above 4GB, which the device may reject - callers log the band).
        match boot::allocate_pages(
            boot::AllocateType::AnyPages,
            uefi::mem::memory_map::MemoryType::BOOT_SERVICES_DATA,
            pages,
        ) {
            Ok(ptr) => {
                unsafe { *host = ptr.as_ptr().cast() };
                Status::SUCCESS
            }
            Err(_) => Status::OUT_OF_RESOURCES,
        }
    }
}

unsafe extern "efiapi" fn raw_free_buffer(
    _this: *mut PciIoRaw,
    pages: usize,
    host: *mut c_void,
) -> Status {
    #[cfg(not(feature = "diag"))]
    {
        let _ = (pages, host);
        Status::UNSUPPORTED
    }
    #[cfg(feature = "diag")]
    {
        let Some(p) = core::ptr::NonNull::new(host.cast::<u8>()) else {
            return Status::INVALID_PARAMETER;
        };
        match unsafe { boot::free_pages(p, pages) } {
            Ok(()) => Status::SUCCESS,
            Err(_) => Status::DEVICE_ERROR,
        }
    }
}

unsafe extern "efiapi" fn raw_get_location(
    this: *mut PciIoRaw,
    seg: *mut usize,
    bus: *mut usize,
    dev: *mut usize,
    fun: *mut usize,
) -> Status {
    if seg.is_null() || bus.is_null() || dev.is_null() || fun.is_null() {
        return Status::INVALID_PARAMETER;
    }
    let rp = raw_from_this(this);
    unsafe {
        *seg = rp.seg;
        *bus = rp.bus;
        *dev = rp.dev;
        *fun = rp.fun;
    }
    Status::SUCCESS
}

fn attrs_from_cmd(cmd: u16) -> u64 {
    // EFI_PCI_IO_ATTRIBUTE_IO=0x100, MEMORY=0x200, BUS_MASTER=0x400 map to
    // PCI COMMAND bits 0..2 by the same <<8 relation EDK2 uses.
    ((cmd & 0x7) as u64) << 8
}

#[cfg(feature = "diag")]
fn cmd_with_attrs(cmd: u16, mask: u64) -> u16 {
    let mut out = cmd;
    if mask & 0x100 != 0 {
        out |= 0x1;
    }
    if mask & 0x200 != 0 {
        out |= 0x2;
    }
    if mask & 0x400 != 0 {
        out |= 0x4;
    }
    out
}

unsafe extern "efiapi" fn raw_attributes(
    this: *mut PciIoRaw,
    operation: u32,
    attributes: u64,
    result: *mut u64,
) -> Status {
    let rp = raw_from_this(this);
    let (bus, dev, fun) = match (
        u8::try_from(rp.bus),
        u8::try_from(rp.dev),
        u8::try_from(rp.fun),
    ) {
        (Ok(b), Ok(d), Ok(f)) => (b, d, f),
        _ => return Status::INVALID_PARAMETER,
    };
    let Some(cmd) = rp.rb.cfg_read_u16(bus, dev, fun, 0x04) else {
        return Status::DEVICE_ERROR;
    };
    match operation {
        0 => {
            if !result.is_null() {
                unsafe { *result = attrs_from_cmd(cmd) };
            }
            Status::SUCCESS
        }
        1 | 2 => {
            #[cfg(not(feature = "diag"))]
            {
                let _ = attributes;
                Status::UNSUPPORTED
            }
            #[cfg(feature = "diag")]
            {
                let want = if operation == 2 {
                    cmd_with_attrs(cmd, attributes)
                } else {
                    let mut v = cmd & !0x7;
                    if attributes & 0x100 != 0 {
                        v |= 1;
                    }
                    if attributes & 0x200 != 0 {
                        v |= 2;
                    }
                    if attributes & 0x400 != 0 {
                        v |= 4;
                    }
                    v
                };
                let st = rp.rb.cfg_write_u16(bus, dev, fun, 0x04, want);
                if st != Status::SUCCESS {
                    return st;
                }
                let Some(after) = rp.rb.cfg_read_u16(bus, dev, fun, 0x04) else {
                    return Status::DEVICE_ERROR;
                };
                if !result.is_null() {
                    unsafe { *result = attrs_from_cmd(after) };
                }
                Status::SUCCESS
            }
        }
        _ => Status::UNSUPPORTED,
    }
}

unsafe extern "efiapi" fn raw_get_bar_attributes(
    _this: *mut PciIoRaw,
    _bar_index: u8,
    _supports: *mut u64,
    resources: *mut *mut c_void,
) -> Status {
    if !resources.is_null() {
        unsafe { *resources = core::ptr::null_mut() };
    }
    Status::UNSUPPORTED
}

// ---------------------------------------------------------------------------
// Read-only raw-config discovery fallback
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub(crate) struct RawDisplay {
    pub(crate) seg: usize,
    pub(crate) bus: usize,
    pub(crate) dev: usize,
    pub(crate) fun: usize,
    pub(crate) device_id: u16,
    pub(crate) class_code: u32,
    pub(crate) cmd: u16,
    pub(crate) status: u16,
    pub(crate) bar0: u64,
    pub(crate) bar1: u64,
    pub(crate) pmcsr: Option<u16>,
    pub(crate) lnkcap: Option<u32>,
    pub(crate) lnksta: Option<u16>,
}

fn probe_details(rb: &RootBridge, bus: u8, dev: u8, fun: u8, cfg: &[u32; 16]) -> RawDisplay {
    let cmd = (cfg[1] & 0xffff) as u16;
    let status = (cfg[1] >> 16) as u16;
    let class_code = (cfg[2] >> 8) & 0x00ff_ffff;
    let bars = parse_bars(cfg);
    let pm_cap = crate::pci_cap_core::find_cap(
        |off| rb.cfg_read_u32(bus, dev, fun, u32::from(off)),
        crate::pci_cap_core::CAP_ID_PM,
    );
    let pmcsr = pm_cap.and_then(|(off, _)| rb.cfg_read_u16(bus, dev, fun, u32::from(off) + 4));
    let pcie = crate::pci_cap_core::find_cap(
        |off| rb.cfg_read_u32(bus, dev, fun, u32::from(off)),
        crate::pci_cap_core::CAP_ID_PCIE,
    );
    let (lnkcap, lnksta) = match pcie {
        Some((off, _)) => (
            rb.cfg_read_u32(bus, dev, fun, u32::from(off) + 0x0c),
            rb.cfg_read_u16(bus, dev, fun, u32::from(off) + 0x12),
        ),
        None => (None, None),
    };
    RawDisplay {
        seg: rb.seg,
        bus: bus as usize,
        dev: dev as usize,
        fun: fun as usize,
        device_id: (cfg[0] >> 16) as u16,
        class_code,
        cmd,
        status,
        bar0: bars.base[0],
        bar1: bars.base[1],
        pmcsr,
        lnkcap,
        lnksta,
    }
}

fn log_raw_display(d: &RawDisplay) {
    let pm = match d.pmcsr {
        Some(v) => alloc::format!("{v:#06x}(D{})", v & 3),
        None => alloc::string::String::from("none"),
    };
    let lnk = match (d.lnkcap, d.lnksta) {
        (Some(c), Some(s)) => alloc::format!(
            "lnkcap={c:#010x} lnksta={s:#06x} (spd=x{} w=x{} LA={})",
            s & 0xf,
            (s >> 4) & 0x3f,
            if c & 0x0010_0000 != 0 {
                (s & 0x2000 != 0) as u8
            } else {
                ((s & 0x0800 == 0) && ((s >> 4) & 0x3f != 0)) as u8
            }
        ),
        _ => alloc::string::String::from("lnkcap=none lnksta=none"),
    };
    info!(
        "RAW-PCI: hidden NVIDIA display 10de:{:04x} @ {:04x}:{:02x}:{:02x}.{} (no PciIo handle) class={:06x} cmd={:#06x} status={:#06x} PMCSR={pm} {lnk} BAR0={:#x} BAR1={:#x}",
        d.device_id,
        d.seg,
        d.bus,
        d.dev,
        d.fun,
        d.class_code,
        d.cmd,
        d.status,
        d.bar0,
        d.bar1
    );
}

fn display_from_snapshot(
    rb: &RootBridge,
    bus: u8,
    dev: u8,
    fun: u8,
    cfg: &[u32; 16],
) -> Option<RawDisplay> {
    if fun != 0 {
        return None;
    }
    let vendor = (cfg[0] & 0xffff) as u16;
    let class_code = (cfg[2] >> 8) & 0x00ff_ffff;
    if vendor != PCI_VENDOR_NVIDIA || class_code >> 16 != 0x03 {
        return None;
    }
    let bars = parse_bars(cfg);
    if !bars.memory[0] || bar0_valid(rb, bars.base[0]).is_err() {
        info!(
            "RAW-PCI: NVIDIA display {:04x}:{:02x}:{:02x}.{} found in raw config but BAR0 is not usable ({:#x}, {}) - refusing raw fallback target",
            rb.seg,
            bus,
            dev,
            fun,
            bars.base[0],
            bar0_valid(rb, bars.base[0]).err().unwrap_or("invalid")
        );
        return None;
    }
    Some(probe_details(rb, bus, dev, fun, cfg))
}

/// Probe hidden function 0 on every hinted bus/device (hints are NVIDIA
/// auxiliary functions already enumerated through PciIo on the same device).
pub(crate) fn probe_hidden_from_hints(
    hints: &[(usize, usize, usize)],
    existing: &[(usize, usize, usize, usize)],
) -> Option<RawDisplay> {
    for &(seg, bus, dev) in hints {
        let bdf = (seg, bus, dev, 0);
        if existing.iter().any(|e| *e == bdf) {
            continue;
        }
        if let (Ok(b), Ok(d)) = (u8::try_from(bus), u8::try_from(dev)) {
            if let Some(rb) = RootBridge::open(seg, b) {
                info!(
                    "RAW-PCI: NVIDIA auxiliary function hint at {:04x}:{:02x}:{:02x} - probing hidden fn0 {:04x}:{:02x}:{:02x}.0 via raw config",
                    seg, b, d, seg, b, d
                );
                if let Some(cfg) = config_snapshot(&rb, b, d, 0) {
                    let vendor = (cfg[0] & 0xffff) as u16;
                    let device = (cfg[0] >> 16) as u16;
                    let class_code = (cfg[2] >> 8) & 0x00ff_ffff;
                    if vendor != PCI_VENDOR_NVIDIA {
                        info!(
                            "RAW-PCI: fn0 raw config reads vendor={vendor:#06x} device={device:#06x} class={class_code:06x} (not an NVIDIA display function)"
                        );
                        continue;
                    }
                    if class_code >> 16 != 0x03 {
                        info!(
                            "RAW-PCI: fn0 raw config reads NVIDIA 10de:{device:04x} class={class_code:06x} (not a display function, class base != 0x03) - ignoring as GPU target"
                        );
                        continue;
                    }
                    if let Some(d) = display_from_snapshot(&rb, b, d, 0, &cfg) {
                        log_raw_display(&d);
                        return Some(d);
                    }
                } else {
                    info!(
                        "RAW-PCI: fn0 raw config read failed for {:04x}:{:02x}:{:02x}.0 - config-space access blocked or function absent",
                        seg, b, d
                    );
                }
            } else {
                info!(
                    "RAW-PCI: no covering PciRootBridgeIo for segment {} bus {:#04x} - cannot probe hidden fn0",
                    seg, b
                );
            }
        }
    }
    None
}

/// Full raw-config scan for an NVIDIA display function when no auxiliary
/// function hints exist. Very conservative: reads only vendor/device/class
/// on function 0; probes details only for 10de class 03.
pub(crate) fn scan_all_display(
    existing: &[(usize, usize, usize, usize)],
) -> Option<RawDisplay> {
    let handles =
        boot::locate_handle_buffer(SearchType::ByProtocol(&PciRootBridgeIo::GUID)).ok()?;
    let mut seen: Vec<(usize, u8, u8)> = Vec::new();
    for h in handles.iter() {
        let guard = match unsafe {
            boot::open_protocol::<PciRootBridgeIo>(
                OpenProtocolParams {
                    handle: *h,
                    agent: boot::image_handle(),
                    controller: None,
                },
                OpenProtocolAttributes::GetProtocol,
            )
        } {
            Ok(g) => g,
            Err(_) => continue,
        };
        let seg = guard.segment_nr() as usize;
        let mut bus_ranges: Vec<(u8, u8)> = Vec::new();
        let mut mem_ranges: Vec<(u64, u64)> = Vec::new();
        if let Ok(descs) = guard.configuration() {
            for d in descs.iter() {
                if d.resource_range_type == ResourceRangeType::Bus {
                    let lo = d.address_min.min(0xff) as u8;
                    let hi = d.address_max.min(0xff) as u8;
                    if lo <= hi {
                        bus_ranges.push((lo, hi));
                    }
                } else if d.resource_range_type == ResourceRangeType::Memory
                    && d.address_length > 0
                {
                    let end = d
                        .address_min
                        .saturating_add(d.address_length.saturating_sub(1));
                    mem_ranges.push((d.address_min, end));
                }
            }
        }
        if bus_ranges.is_empty() {
            if handles.len() > 1 {
                continue;
            }
            bus_ranges.push((0, 255));
        }
        let ptr = (&*guard as *const PciRootBridgeIo) as *mut PciRootBridgeIoProtocol;
        let rb = RootBridge {
            _guard: guard,
            ptr,
            seg,
            root_bus: bus_ranges.iter().map(|&(lo, _)| lo).min().unwrap_or(0),
            mem_ranges,
        };
        for (lo, hi) in bus_ranges {
            for bus in lo..=hi {
                for dev in 0..32u8 {
                    let key = (seg, bus, dev);
                    if seen.contains(&key) {
                        continue;
                    }
                    let mut id = 0u32;
                    let st = unsafe {
                        rb_cfg_read_raw(
                            rb.ptr,
                            bus,
                            dev,
                            0,
                            0,
                            PciRootBridgeIoProtocolWidth::UINT32,
                            1,
                            &mut id as *mut _ as *mut c_void,
                        )
                    };
                    if st != Status::SUCCESS || (id & 0xffff) as u16 != PCI_VENDOR_NVIDIA {
                        continue;
                    }
                    seen.push(key);
                    let bdf = (seg, bus as usize, dev as usize, 0);
                    if existing.iter().any(|e| *e == bdf) {
                        continue;
                    }
                    if let Some(cfg) = config_snapshot(&rb, bus, dev, 0) {
                        if let Some(d) = display_from_snapshot(&rb, bus, dev, 0, &cfg) {
                            log_raw_display(&d);
                            return Some(d);
                        }
                    }
                }
            }
        }
    }
    info!(
        "RAW-PCI: full raw-config scan found no hidden NVIDIA display function (no PciIo candidates, no usable fallback target)"
    );
    None
}

fn parent_bridges_with(rb: &RootBridge, gpu_bus: u8) -> Vec<(usize, usize, usize, usize)> {
    let mut out = Vec::new();
    let mut visited: Vec<u8> = Vec::new();
    let mut stack: Vec<u8> = alloc::vec![rb.root_bus];
    while let Some(bus) = stack.pop() {
        if visited.contains(&bus) {
            continue;
        }
        visited.push(bus);
        for dev in 0..32u8 {
            for fun in 0..8u8 {
                let Some(id) = rb.cfg_read_u32(bus, dev, fun, 0x00) else {
                    continue;
                };
                let vendor = (id & 0xffff) as u16;
                if vendor == 0xffff || vendor == 0 {
                    continue;
                }
                let Some(cls) = rb.cfg_read_u32(bus, dev, fun, 0x08) else {
                    continue;
                };
                let base = (cls >> 24) as u8;
                let sub = ((cls >> 16) & 0xff) as u8;
                if base != 0x06 || sub != 0x04 {
                    continue;
                }
                let Some(hdr) = rb.cfg_read_u32(bus, dev, fun, 0x0c) else {
                    continue;
                };
                if ((hdr >> 16) & 0x7f) as u8 != 1 {
                    continue;
                }
                let Some(buses) = rb.cfg_read_u32(bus, dev, fun, 0x18) else {
                    continue;
                };
                let sec = ((buses >> 8) & 0xff) as u8;
                let subordinate = ((buses >> 16) & 0xff) as u8;
                if sec == 0 || subordinate < sec {
                    continue;
                }
                if sec <= gpu_bus && gpu_bus <= subordinate {
                    let bdf = (rb.seg, bus as usize, dev as usize, fun as usize);
                    if !out.contains(&bdf) {
                        out.push(bdf);
                    }
                    if sec < gpu_bus && !visited.contains(&sec) {
                        stack.push(sec);
                    }
                }
            }
        }
    }
    out
}

#[cfg(feature = "diag")]
pub(crate) fn find_parent_bridges(seg: usize, gpu_bus: u8) -> Vec<(usize, usize, usize, usize)> {
    RootBridge::open(seg, gpu_bus)
        .map(|rb| parent_bridges_with(&rb, gpu_bus))
        .unwrap_or_default()
}

/// Read-only raw-config dump of the bridges above `gpu_bus` (issue #541:
/// the hidden root port is still readable through the root bridge even when
/// its PciIo handle is absent).
pub(crate) fn log_parent_bridges(seg: usize, gpu_bus: u8) {
    let Some(rb) = RootBridge::open(seg, gpu_bus) else {
        info!(
            "RAW-PCI: parent bridge raw scan unavailable for segment {} bus {:#04x}",
            seg, gpu_bus
        );
        return;
    };
    let parents = parent_bridges_with(&rb, gpu_bus);
    if parents.is_empty() {
        info!(
            "RAW-PCI: no raw-config parent bridge covering segment {} bus {:#04x}",
            seg, gpu_bus
        );
        return;
    }
    for &(pseg, pbus, pdev, pfun) in parents.iter() {
        let (b, d, f) = (pbus as u8, pdev as u8, pfun as u8);
        let id = rb.cfg_read_u32(b, d, f, 0x00).unwrap_or(0xffff_ffff);
        let cls = rb.cfg_read_u32(b, d, f, 0x08).unwrap_or(0xffff_ffff);
        let buses = rb.cfg_read_u32(b, d, f, 0x18).unwrap_or(0xffff_ffff);
        let cmd = rb.cfg_read_u16(b, d, f, 0x04).unwrap_or(0xffff);
        let pm = crate::pci_cap_core::find_cap(
            |off| rb.cfg_read_u32(b, d, f, u32::from(off)),
            crate::pci_cap_core::CAP_ID_PM,
        )
        .and_then(|(off, _)| rb.cfg_read_u16(b, d, f, u32::from(off) + 4));
        let (lnkcap, lnksta) = match crate::pci_cap_core::find_cap(
            |off| rb.cfg_read_u32(b, d, f, u32::from(off)),
            crate::pci_cap_core::CAP_ID_PCIE,
        ) {
            Some((off, _)) => (
                rb.cfg_read_u32(b, d, f, u32::from(off) + 0x0c),
                rb.cfg_read_u16(b, d, f, u32::from(off) + 0x12),
            ),
            None => (None, None),
        };
        let bcr = rb.cfg_read_u16(b, d, f, 0x3e);
        info!(
            "RAW-PCI: parent bridge {:04x}:{:02x}:{:02x}.{} {:04x}:{:04x} class={:06x} buses={:#010x} cmd={:#06x} pmcsr={:?} lnkcap={:?} lnksta={:?} bcr={:?} (raw config, handle may be absent)",
            pseg,
            b,
            d,
            f,
            id & 0xffff,
            id >> 16,
            (cls >> 8) & 0x00ff_ffff,
            buses,
            cmd,
            pm,
            lnkcap,
            lnksta,
            bcr
        );
    }
}

/// Enable/clear bus-master on a bridge found through raw config. Returns
/// (before, after) when the config access succeeded.
#[cfg(feature = "diag")]
pub(crate) fn raw_set_bridge_bme(
    seg: usize,
    bus: u8,
    dev: u8,
    fun: u8,
    enable: bool,
) -> Option<(u16, u16)> {
    let rb = RootBridge::open(seg, bus)?;
    let before = rb.cfg_read_u16(bus, dev, fun, 0x04)?;
    let want = if enable { before | 0x0004 } else { before & !0x0004 };
    if want == before {
        return Some((before, before));
    }
    let st = rb.cfg_write_u16(bus, dev, fun, 0x04, want);
    if st != Status::SUCCESS {
        return None;
    }
    let after = rb.cfg_read_u16(bus, dev, fun, 0x04)?;
    Some((before, after))
}
