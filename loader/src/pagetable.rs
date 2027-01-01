//! Runtime binding for the #495 `acpi_widen_map = direct` arm: boot-services
//! page-table page allocation, live PTE mutation via
//! [`crate::pagetable_core`], BSP reload + EFI_MP_SERVICES AP TLB shootdown,
//! full-window verification and verified rollback.
//!
//! Fail-closed prerequisites (checked before any page-table write): CR0.PG
//! and PAE set, CR4.LA57 clear (4-level paging only), physical addresses in
//! the low canonical half, and no AMD SME/SEV or Intel TDX encryption
//! environment. The mapping is installed after standard firmware interfaces
//! (EFI_CPU_ARCH_PROTOCOL.SetMemoryAttributes) failed to establish it.

use alloc::format;
use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::ptr::{null_mut, read_volatile, write_volatile, NonNull};
use core::sync::atomic::{AtomicUsize, Ordering};
use log::info;
use uefi::boot::{self, AllocateType};
use uefi::mem::memory_map::MemoryType;
use uefi::Status;

use crate::pagetable_core as pc;

const EFI_MEMORY_UC: u64 = 0x1;
const AP_TIMEOUT_US: usize = 5_000_000;
const CPU_ARCH_GUID: uefi::Guid = uefi::guid!("26baccb1-6f42-11d4-bce7-0080c73c8881");
const PHYS_MASK: u64 = pc::PHYS_MASK;

#[repr(C)]
struct CpuArchProto {
    flush_data_cache: usize,
    enable_interrupt: usize,
    disable_interrupt: usize,
    get_interrupt_state: usize,
    init: usize,
    register_interrupt_handler: usize,
    get_timer_value: usize,
    set_memory_attributes:
        Option<unsafe extern "efiapi" fn(*mut CpuArchProto, u64, u64, u64) -> Status>,
    number_of_timers: u32,
    dma_buffer_alignment: u32,
}

#[repr(C)]
struct MpServicesProto {
    get_number_of_processors:
        unsafe extern "efiapi" fn(*mut MpServicesProto, *mut usize, *mut usize) -> Status,
    get_processor_info: usize,
    startup_all_aps: unsafe extern "efiapi" fn(
        *mut MpServicesProto,
        unsafe extern "efiapi" fn(*mut c_void),
        u8,
        *mut c_void,
        usize,
        *mut c_void,
        *mut *mut usize,
    ) -> Status,
}

#[derive(Debug)]
pub enum DirectError {
    /// Refused/failed before any net page-table change remained; state was
    /// rolled back and verified, zero net mapping writes.
    Refused(&'static str),
    /// Rollback verification or TLB synchronization failed; caller must halt.
    Fatal(&'static str),
}

struct RealMem {
    cr3: u64,
}

impl pc::TableMem for RealMem {
    fn read_u64(&mut self, addr: u64) -> u64 {
        // SAFETY: caller only passes page-table pages validated low-canonical
        // and mapped by the firmware/live tables.
        unsafe { read_volatile(addr as *const u64) }
    }

    fn write_u64(&mut self, addr: u64, value: u64) {
        // SAFETY: same invariant as read_u64.
        unsafe { write_volatile(addr as *mut u64, value) };
    }

    fn alloc_page(&mut self) -> Option<u64> {
        let alloc = boot::allocate_pages(
            AllocateType::AnyPages,
            MemoryType::BOOT_SERVICES_DATA,
            1,
        )
        .ok()?;
        let ptr = alloc.as_ptr();
        let addr = ptr as u64;
        if addr == 0
            || addr & 0xfff != 0
            || addr >> 48 != 0
            || !pc::identity_mapped_writable(self.cr3, addr, |a| unsafe {
                read_volatile(a as *const u64)
            })
        {
            unsafe {
                let _ = boot::free_pages(alloc, 1);
            }
            return None;
        }
        // SAFETY: freshly allocated one-page boot-services buffer.
        unsafe { core::ptr::write_bytes(ptr, 0, 4096) };
        Some(addr)
    }
}

fn read_cr0() -> u64 {
    let v: u64;
    // SAFETY: ring-0 control-register read.
    unsafe { core::arch::asm!("mov {}, cr0", out(reg) v, options(nomem, nostack, preserves_flags)) };
    v
}

fn read_cr4() -> u64 {
    let v: u64;
    // SAFETY: ring-0 control-register read.
    unsafe { core::arch::asm!("mov {}, cr4", out(reg) v, options(nomem, nostack, preserves_flags)) };
    v
}

fn read_cr3() -> u64 {
    let v: u64;
    // SAFETY: ring-0 control-register read.
    unsafe { core::arch::asm!("mov {}, cr3", out(reg) v, options(nomem, nostack, preserves_flags)) };
    v
}

fn reload_cr3(cr3: u64) {
    // SAFETY: writing the current CR3 with nominally identical value flushes
    // non-global TLB entries; IF/stack untouched.
    unsafe {
        core::arch::asm!("mfence", options(nostack, preserves_flags));
        core::arch::asm!("mov cr3, {}", in(reg) cr3, options(nostack, preserves_flags));
    }
}

unsafe fn cpuid(eax_in: u32, ecx_in: u32) -> [u32; 4] {
    let (a, c, d, b64): (u32, u32, u32, u64);
    // SAFETY: CPUID exists on every x86-64 CPU; rbx is preserved.
    unsafe {
        core::arch::asm!(
            "push rbx",
            "cpuid",
            "mov r8d, ebx",
            "pop rbx",
            inout("eax") eax_in => a,
            inout("ecx") ecx_in => c,
            out("edx") d,
            out("r8") b64,
            options(preserves_flags),
        );
    }
    [a, b64 as u32, c, d]
}

fn encryption_environment() -> Option<&'static str> {
    // AMD SME/SEV family: CPUID Fn8000_001F EAX bits 0..3 (SME, SEV,
    // SEV-ES, SEV-SNP). Refuse any enabled/supported memory encryption.
    let ext = unsafe { cpuid(0x8000_0000, 0) };
    if ext[0] >= 0x8000_001F {
        let leaf = unsafe { cpuid(0x8000_001F, 0) };
        if leaf[0] & 0xF != 0 {
            return Some("AMD SME/SEV reported by CPUID 0x8000001F");
        }
    }
    // Intel TDX/SEAM: CPUID leaf 0x21 is reserved for TDX discovery. If the
    // basic max leaf reaches it and the leaf reports any nonzero value,
    // refuse rather than trusting raw page-table writes under an encrypted
    // guest/SEAM environment.
    let basic = unsafe { cpuid(0, 0) };
    if basic[0] >= 0x21 {
        let tdx = unsafe { cpuid(0x21, 0) };
        if tdx != [0, 0, 0, 0] {
            return Some("Intel TDX/SEAM discovery leaf 0x21 nonzero");
        }
    }
    None
}

fn locate_protocol_raw<T>(guid: &uefi::Guid) -> Option<*mut T> {
    let st = uefi::table::system_table_raw()?;
    // SAFETY: boot services are live during Stage C.
    let bt = unsafe { st.as_ref().boot_services };
    if bt.is_null() {
        return None;
    }
    let mut p: *mut c_void = null_mut();
    // SAFETY: LocateProtocol is a read-only boot-services lookup.
    let status = unsafe { ((*bt).locate_protocol)(guid, null_mut(), &mut p) };
    if status == Status::SUCCESS && !p.is_null() {
        Some(p.cast())
    } else {
        None
    }
}

/// Try the standard EFI_CPU_ARCH_PROTOCOL.SetMemoryAttributes path first.
/// Returns true only if the call was made and returned SUCCESS; the caller
/// must still re-walk/verify the full window before treating it as mapped.
pub fn try_standard_cpu_arch_map(base: u64, len: u64) -> bool {
    let Some(p) = locate_protocol_raw::<CpuArchProto>(&CPU_ARCH_GUID) else {
        info!("ACPI-WIDEN-MAP: standard interface - EFI_CPU_ARCH_PROTOCOL unavailable");
        return false;
    };
    // SAFETY: protocol pointer located by GUID; layout matches UEFI 2.x
    // EFI_CPU_ARCH_PROTOCOL through SetMemoryAttributes + timer fields.
    let proto = unsafe { &mut *p };
    let Some(set) = proto.set_memory_attributes else {
        info!("ACPI-WIDEN-MAP: standard interface - SetMemoryAttributes slot missing");
        return false;
    };
    info!(
        "ACPI-WIDEN-MAP: standard interface - calling EFI_CPU_ARCH_PROTOCOL.SetMemoryAttributes(base {base:#x}, len {len:#x}, attributes {EFI_MEMORY_UC:#x})"
    );
    // SAFETY: valid protocol instance and arguments from the Stage C plan.
    let status = unsafe { set(proto, base, len, EFI_MEMORY_UC) };
    info!("ACPI-WIDEN-MAP: standard interface - SetMemoryAttributes returned {status:?}");
    status == Status::SUCCESS
}

fn mp_counts(mp: *mut MpServicesProto) -> Option<(usize, usize)> {
    let (mut total, mut enabled) = (0usize, 0usize);
    // SAFETY: protocol pointer located by GUID and still live.
    let status = unsafe { ((*mp).get_number_of_processors)(mp, &mut total, &mut enabled) };
    if status == Status::SUCCESS && total > 0 && enabled > 0 && enabled <= total {
        Some((total, enabled))
    } else {
        None
    }
}

struct TlbCtx {
    expected_cr3: u64,
    asked: AtomicUsize,
    done: AtomicUsize,
    mismatch: AtomicUsize,
}

struct TlbCell(UnsafeCell<TlbCtx>);
// SAFETY: single-threaded BSP sets up the context before StartupAllAPs;
// APs only read expected_cr3 and update atomics.
unsafe impl Sync for TlbCell {}
static TLB_CTX: TlbCell = TlbCell(UnsafeCell::new(TlbCtx {
    expected_cr3: 0,
    asked: AtomicUsize::new(0),
    done: AtomicUsize::new(0),
    mismatch: AtomicUsize::new(0),
}));

unsafe extern "efiapi" fn ap_tlb_flush(_arg: *mut c_void) {
    let cr3 = read_cr3();
    // SAFETY: static context initialized by the BSP before StartupAllAPs.
    let ctx = unsafe { &*TLB_CTX.0.get() };
    if (cr3 & PHYS_MASK) != ctx.expected_cr3 {
        ctx.mismatch.fetch_add(1, Ordering::SeqCst);
    } else {
        reload_cr3(cr3);
    }
    ctx.asked.fetch_add(1, Ordering::SeqCst);
    ctx.done.fetch_add(1, Ordering::SeqCst);
}

fn shootdown_aps(mp: *mut c_void, cr3: u64) -> Result<usize, &'static str> {
    if mp.is_null() {
        return Err("MP Services pointer missing for AP TLB shootdown");
    }
    let mp = mp.cast::<MpServicesProto>();
    let (total, enabled) = mp_counts(mp).ok_or("GetNumberOfProcessors failed")?;
    let _ = total;
    if enabled <= 1 {
        return Ok(1);
    }
    let base = TLB_CTX.0.get();
    // SAFETY: single-threaded BSP; no AP is running the flush callback before
    // StartupAllAPs; the context is static so a timeout cannot leave a
    // dangling stack pointer.
    unsafe {
        let ctx = &mut *base;
        ctx.expected_cr3 = cr3 & PHYS_MASK;
        ctx.asked.store(0, Ordering::SeqCst);
        ctx.done.store(0, Ordering::SeqCst);
        ctx.mismatch.store(0, Ordering::SeqCst);
    }
    // SAFETY: synchronous StartupAllAPs with null WaitEvent.
    let status = unsafe {
        ((*mp).startup_all_aps)(
            mp,
            ap_tlb_flush,
            1,
            null_mut(),
            AP_TIMEOUT_US,
            null_mut(),
            null_mut(),
        )
    };
    if status != Status::SUCCESS {
        info!("ACPI-WIDEN-MAP: AP TLB shootdown StartupAllAPs status {status:?}");
        return Err("AP TLB shootdown StartupAllAPs failed/timeout");
    }
    // SAFETY: static cell; atomic loads after synchronous call.
    let (asked, done, mismatch) = unsafe {
        let ctx = &*base;
        (
            ctx.asked.load(Ordering::SeqCst),
            ctx.done.load(Ordering::SeqCst),
            ctx.mismatch.load(Ordering::SeqCst),
        )
    };
    if asked != enabled - 1 || done != enabled - 1 || mismatch != 0 {
        info!(
            "ACPI-WIDEN-MAP: AP TLB shootdown incomplete asked={asked} done={done} enabled={enabled} cr3_mismatch={mismatch}"
        );
        return Err("not all APs confirmed the CR3 reload");
    }
    Ok(enabled)
}

fn flush_all_tlbs(mp: *mut c_void, cr3: u64) -> bool {
    reload_cr3(cr3);
    match shootdown_aps(mp, cr3) {
        Ok(n) => {
            info!(
                "ACPI-WIDEN-MAP: TLB flush complete - BSP CR3 reload + {n} enabled processor(s) synchronized"
            );
            true
        }
        Err(e) => {
            info!("ACPI-WIDEN-MAP: TLB flush FAILED - {e}");
            false
        }
    }
}

fn free_txn_pages(txn: &mut pc::MappingTxn) {
    for page in txn.allocs.drain(..) {
        let Some(ptr) = NonNull::new(page as *mut u8) else {
            continue;
        };
        // SAFETY: page was returned by boot::allocate_pages(1) and is no
        // longer referenced by any page table after rollback + TLB flush.
        if unsafe { boot::free_pages(ptr, 1) }.is_err() {
            info!("ACPI-WIDEN-MAP: warning - failed to free page-table page {page:#x}");
        }
    }
}

fn cleanup_failed_mapping(
    mem: &mut RealMem,
    txn: &mut pc::MappingTxn,
    mp: *mut c_void,
    cr3: u64,
) -> bool {
    let restored = pc::rollback(mem, txn);
    if !restored {
        info!("ACPI-WIDEN-MAP: rollback FAILED to verify restored page-table entries");
        return false;
    }
    if !flush_all_tlbs(mp, cr3) {
        info!("ACPI-WIDEN-MAP: rollback TLB flush FAILED - not freeing page-table pages");
        return false;
    }
    free_txn_pages(txn);
    true
}

/// Verify the entire `[base, base+len)` window is identity-mapped writable in
/// the current (BSP) page tables, without touching MMIO. Returns checks count.
pub fn verify_window_writable(base: u64, len: u64) -> Result<u64, &'static str> {
    let cr0 = read_cr0();
    if (cr0 >> 31) & 1 == 0 || (cr0 >> 5) & 1 == 0 {
        return Err("CR0.PG/PAE clear");
    }
    let cr4 = read_cr4();
    if (cr4 >> 12) & 1 != 0 {
        return Err("CR4.LA57 set (4-level walker refuses)");
    }
    let cr3 = read_cr3();
    pc::verify_identity_range(cr3, base, len, true, |a| unsafe {
        read_volatile(a as *const u64)
    })
}

/// An installed direct-mapping transaction. Keeping this alive after Stage C
/// succeeds preserves the page-table pages for the handoff; `rollback` is
/// used by the Stage C failure path.
pub struct DirectMapping {
    cr3: u64,
    base: u64,
    len: u64,
    mp: *mut c_void,
    txn: pc::MappingTxn,
    rolled_back: bool,
}

impl DirectMapping {
    pub fn stats_line(&self) -> alloc::string::String {
        format!(
            "base={:#x} len={:#x} mapped_2m={} mapped_4k={} already={} split_1g={} split_2m={} page_table_pages={} entry_changes={}",
            self.base,
            self.len,
            self.txn.mapped_2m,
            self.txn.mapped_4k,
            self.txn.already_mapped,
            self.txn.split_1g,
            self.txn.split_2m,
            self.txn.allocs.len(),
            self.txn.changes.len()
        )
    }

    /// Restore every PTE change, flush TLB on BSP + all APs, verify, and free
    /// the allocated page-table pages. Returns false when the caller must
    /// halt without chain-load (restore verification or shootdown failed).
    pub fn rollback(&mut self) -> bool {
        if self.rolled_back {
            return true;
        }
        let mut mem = RealMem { cr3: self.cr3 };
        let restored = pc::rollback(&mut mem, &mut self.txn);
        info!(
            "ACPI-WIDEN-MAP: rollback restored {} page-table change(s) - entry readback {}",
            restored,
            if restored { "verified" } else { "MISMATCH" }
        );
        if !restored {
            return false;
        }
        reload_cr3(self.cr3);
        if let Err(e) = shootdown_aps(self.mp, self.cr3) {
            info!(
                "ACPI-WIDEN-MAP: rollback AP TLB shootdown failed ({e}); not freeing page-table pages"
            );
            return false;
        }
        info!(
            "ACPI-WIDEN-MAP: rollback TLB flush complete (BSP + APs); freeing {} page-table page(s)",
            self.txn.allocs.len()
        );
        free_txn_pages(&mut self.txn);
        self.rolled_back = true;
        true
    }
}

fn preflight_direct_env(base: u64, len: u64) -> Result<(u64, u64, u64, u64), DirectError> {
    let cr0 = read_cr0();
    if (cr0 >> 31) & 1 == 0 {
        return Err(DirectError::Refused("CR0.PG clear (paging off)"));
    }
    if (cr0 >> 5) & 1 == 0 {
        return Err(DirectError::Refused("CR0.PAE clear"));
    }
    let cr4 = read_cr4();
    if (cr4 >> 12) & 1 != 0 {
        return Err(DirectError::Refused("CR4.LA57 set - only 4-level paging is supported"));
    }
    if let Some(enc) = encryption_environment() {
        return Err(DirectError::Refused(enc));
    }
    let cr3 = read_cr3();
    if cr3 & PHYS_MASK == 0 || cr3 & 0xfff != 0 || cr3 >> 48 != 0 {
        return Err(DirectError::Refused("CR3 root is not a low-canonical page-table base"));
    }
    let end = match base.checked_add(len) {
        Some(v) if v <= (1u64 << 48) => v,
        _ => return Err(DirectError::Refused("window outside the 4-level low canonical range")),
    };
    if base & 0xfff != 0 || len & 0xfff != 0 || end == base {
        return Err(DirectError::Refused("window is not 4 KiB aligned and non-empty"));
    }
    Ok((cr0, cr4, cr3, end))
}

/// Fail-closed environment preflight run before any standard CPU Arch
/// interface attempt or direct PTE write (CR0.PG/PAE, CR4.LA57 off, no
/// SME/SEV/TDX, low-canonical CR3 and window, 4 KiB alignment).
pub fn preflight_direct(base: u64, len: u64) -> Result<(), DirectError> {
    preflight_direct_env(base, len).map(|_| ())
}

/// Install an identity+writable mapping in the live 4-level page tables.
/// Standard CPU Arch attributes are attempted by the caller first; this
/// performs the explicit direct PTE path with full rollback on failure.
pub fn install_direct_mapping(
    base: u64,
    len: u64,
    mp: *mut c_void,
) -> Result<DirectMapping, DirectError> {
    let (cr0, cr4, cr3, end) = preflight_direct_env(base, len)?;
    info!(
        "ACPI-WIDEN-MAP: DIRECT install begin window [{base:#x},{end:#x}) len {len:#x} CR3={cr3:#x} CR0={cr0:#x} CR4={cr4:#x} (4-level identity writable; rollback-journaled)"
    );
    let mut mem = RealMem { cr3 };
    let mut txn = match pc::map_identity_range(&mut mem, cr3, base, len) {
        Ok(txn) => txn,
        Err(fail) => {
            let mut txn = fail.txn;
            info!(
                "ACPI-WIDEN-MAP: DIRECT map failed ({:?}) after {} change(s) / {} page-table page(s) - rolling back",
                fail.error,
                txn.changes.len(),
                txn.allocs.len()
            );
            if !cleanup_failed_mapping(&mut mem, &mut txn, mp, cr3) {
                return Err(DirectError::Fatal(
                    "direct page-table mapping failed and rollback verification/TLB flush could not be confirmed",
                ));
            }
            return Err(DirectError::Refused("direct page-table mapping failed (rolled back and verified)"));
        }
    };
    info!(
        "ACPI-WIDEN-MAP: DIRECT entries installed: mapped_2m={} mapped_4k={} already={} split_1g={} split_2m={} changed_entries={} allocated_pages={} - flushing TLB and verifying full window",
        txn.mapped_2m,
        txn.mapped_4k,
        txn.already_mapped,
        txn.split_1g,
        txn.split_2m,
        txn.changes.len(),
        txn.allocs.len()
    );
    if !flush_all_tlbs(mp, cr3) {
        if !cleanup_failed_mapping(&mut mem, &mut txn, mp, cr3) {
            return Err(DirectError::Fatal(
                "post-install TLB flush failed and rollback could not be confirmed",
            ));
        }
        return Err(DirectError::Refused(
            "AP TLB shootdown failed after direct mapping (rolled back and verified)",
        ));
    }
    match pc::verify_identity_range(cr3, base, len, true, |a| unsafe {
        read_volatile(a as *const u64)
    }) {
        Ok(checks) => info!(
            "ACPI-WIDEN-MAP: DIRECT full-window verification PASS ({checks} leaf checks across [{base:#x},{end:#x}))"
        ),
        Err(e) => {
            info!("ACPI-WIDEN-MAP: DIRECT full-window verification FAILED ({e}) - rolling back");
            if !cleanup_failed_mapping(&mut mem, &mut txn, mp, cr3) {
                return Err(DirectError::Fatal(
                    "post-install verification failed and rollback could not be confirmed",
                ));
            }
            return Err(DirectError::Refused(
                "direct mapping full-window verification failed (rolled back and verified)",
            ));
        }
    }
    Ok(DirectMapping {
        cr3,
        base,
        len,
        mp,
        txn,
        rolled_back: false,
    })
}
