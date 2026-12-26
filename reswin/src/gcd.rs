//! Read-only DXE GCD memory-space descriptor model used by Stage B.
//!
//! `EFI_DXE_SERVICES.GetMemorySpaceDescriptor()` returns one
//! `EFI_GCD_MEMORY_SPACE_DESCRIPTOR` covering the queried address. This
//! module owns the exact x64 layout and the free-MMIO window rule so the
//! loader can treat a firmware-declared free MMIO descriptor as a
//! High-confidence Stage B expansion target.
//!
//! The query is observational: an unallocated MMIO descriptor is not an
//! ACPI `_CRS` grant, does not prove hardware routing, and GCD ownership
//! is not an OS-visible reservation after ExitBootServices.

use crate::map::Window;

/// `EfiGcdMemoryTypeMemoryMappedIo`.
pub const MEMORY_MAPPED_IO: u32 = 3;

/// `EFI_GCD_MEMORY_SPACE_DESCRIPTOR` (x64 layout).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GcdDescriptor {
    pub base: u64,
    pub length: u64,
    pub capabilities: u64,
    pub attributes: u64,
    pub kind: u32,
    pub image: usize,
    pub device: usize,
}

impl GcdDescriptor {
    /// Last byte covered by this descriptor (None for zero/overflow length).
    pub fn end(&self) -> Option<u64> {
        self.length.checked_sub(1)?.checked_add(self.base)
    }

    /// True when this single descriptor geometrically covers `window`.
    pub fn covers(&self, window: Window) -> bool {
        self.length != 0
            && window.start >= self.base
            && self.end().is_some_and(|end| window.end <= end)
    }

    /// Full range when this is an unallocated MMIO GCD descriptor.
    pub fn free_mmio_window(&self) -> Option<Window> {
        if self.kind != MEMORY_MAPPED_IO || self.image != 0 || self.device != 0 {
            return None;
        }
        let end = self.end()?;
        Window::new(self.base, end)
    }
}

/// Classification of one queried pool against the GCD descriptor at its base.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PoolState {
    /// One unallocated MMIO descriptor covers the whole pool.
    FreeMmio,
    /// An MMIO descriptor covers the pool but has an image/device owner.
    AllocatedMmio,
    /// The covering descriptor is not MMIO (kind carried for diagnostics).
    OtherType(u32),
    /// The descriptor containing the pool base ends before the pool does;
    /// the pool is not one contiguous GCD descriptor (or base is outside).
    Partial,
    /// Descriptor length/base is malformed.
    Invalid,
}

pub fn classify_pool(pool: Window, desc: &GcdDescriptor) -> PoolState {
    if desc.length == 0 || desc.base.checked_add(desc.length).is_none() {
        return PoolState::Invalid;
    }
    if !desc.covers(pool) {
        return PoolState::Partial;
    }
    if desc.kind != MEMORY_MAPPED_IO {
        return PoolState::OtherType(desc.kind);
    }
    if desc.image == 0 && desc.device == 0 {
        PoolState::FreeMmio
    } else {
        PoolState::AllocatedMmio
    }
}

pub fn kind_name(kind: u32) -> &'static str {
    match kind {
        0 => "non-existent",
        1 => "reserved",
        2 => "system-memory",
        3 => "mmio",
        4 => "persistent",
        5 => "more-reliable",
        6 => "unaccepted",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(start: u64, len: u64) -> Window {
        Window::from_start_len(start, len).unwrap()
    }

    fn mmio(base: u64, len: u64, image: usize, device: usize) -> GcdDescriptor {
        GcdDescriptor {
            base,
            length: len,
            capabilities: 0x8000_0000_0000_0001,
            attributes: 0,
            kind: MEMORY_MAPPED_IO,
            image,
            device,
        }
    }

    #[test]
    fn free_mmio_descriptor_may_be_larger_than_pool() {
        let pool = w(0x20_0000_0000, 0x10_0000_0000);
        let desc = mmio(0x10_0000_0000, 0x30_0000_0000, 0, 0);
        assert!(desc.covers(pool));
        assert_eq!(classify_pool(pool, &desc), PoolState::FreeMmio);
    }

    #[test]
    fn free_mmio_window_requires_mmio_and_no_owner() {
        let free = mmio(0x20_0000_0000, 0xfe0000000, 0, 0);
        assert_eq!(
            free.free_mmio_window(),
            Some(w(0x20_0000_0000, 0xfe0000000))
        );
        assert_eq!(mmio(0x20_0000_0000, 0x1000, 1, 0).free_mmio_window(), None);
        let mut other = free;
        other.kind = 1;
        assert_eq!(other.free_mmio_window(), None);
        assert_eq!(mmio(0x20_0000_0000, 0, 0, 0).free_mmio_window(), None);
    }

    #[test]
    fn owner_makes_it_allocated() {
        let pool = w(0x20_0000_0000, 0x1000);
        assert_eq!(
            classify_pool(pool, &mmio(0x20_0000_0000, 0x2000, 0x1234, 0)),
            PoolState::AllocatedMmio
        );
        assert_eq!(
            classify_pool(pool, &mmio(0x20_0000_0000, 0x2000, 0, 0x5678)),
            PoolState::AllocatedMmio
        );
    }

    #[test]
    fn non_mmio_kind_is_reported() {
        let pool = w(0x20_0000_0000, 0x1000);
        let mut desc = mmio(0x20_0000_0000, 0x2000, 0, 0);
        desc.kind = 1; // reserved
        assert_eq!(classify_pool(pool, &desc), PoolState::OtherType(1));
    }

    #[test]
    fn shorter_or_disjoint_descriptor_is_partial() {
        let pool = w(0x20_0000_0000, 0x4000);
        assert_eq!(
            classify_pool(pool, &mmio(0x20_0000_0000, 0x2000, 0, 0)),
            PoolState::Partial
        );
        assert_eq!(
            classify_pool(pool, &mmio(0x20_0001_0000, 0x4000, 0, 0)),
            PoolState::Partial
        );
    }

    #[test]
    fn malformed_descriptor_is_invalid() {
        let pool = w(0x20_0000_0000, 0x1000);
        assert_eq!(
            classify_pool(pool, &mmio(0x20_0000_0000, 0, 0, 0)),
            PoolState::Invalid
        );
        let overflow = GcdDescriptor {
            base: u64::MAX,
            length: 2,
            kind: MEMORY_MAPPED_IO,
            ..Default::default()
        };
        assert_eq!(classify_pool(pool, &overflow), PoolState::Invalid);
    }

    #[test]
    fn kind_names_cover_gcd_enum() {
        assert_eq!(kind_name(3), "mmio");
        assert_eq!(kind_name(9), "unknown");
    }
}
