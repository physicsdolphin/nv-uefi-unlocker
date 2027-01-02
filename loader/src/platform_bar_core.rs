//! Pure host-testable PCI endpoint BAR walk classification helpers.
//!
//! UEFI `PciIo::GetBarAttributes` reports `gran = 32` for a hardware 64-bit
//! memory BAR whenever firmware placed it below 4 GiB (observed on HP
//! EliteDesk 800 G5 `00:14.2`, Intel Shared SRAM `8086:a36f`, issue #641).
//! Advancing the config-space offset solely from `gran == 64` misreads the
//! high dword (`0x14`) as the next logical BAR (`0x18`), triggering a false
//! walk/bookkeeping mismatch and refusing Stage B ReBAR placement.
//!
//! Zero `uefi` imports so `sim/tests/platform_bar_walk.rs` tests the exact
//! production helper on the host.

/// True when a live PCI config BAR low dword is readable and encodes a
/// 64-bit memory BAR (`bit 0 == 0` memory, `bits [2:1] == 0b10` 64-bit).
#[inline]
pub(crate) fn live_bar_is_64bit_mem(live: u32) -> bool {
    live != 0xFFFF_FFFF && (live & 1) == 0 && ((live >> 1) & 3) == 2
}

/// Classification of one logical BAR slot during the endpoint config walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BarStep {
    /// Bytes to advance the PCI config offset for the next logical BAR.
    pub advance: u32,
    /// True when the slot is a 64-bit memory BAR (per bookkeeping or live bits).
    pub is_64: bool,
    /// True when the live config dword matches the expected memory BAR class.
    pub type_ok: bool,
}

/// Classify a logical BAR slot using both `GetBarAttributes` bookkeeping
/// (`Some((res_type, base, len, gran))`) and the live BAR low dword.
///
/// Matches the live-width fallback already used in `loader::revive`: a
/// hardware 64-bit memory BAR always consumes two config dwords (8 bytes),
/// even when firmware assigned it below 4 GiB and reported `gran = 32`, or
/// when bookkeeping is missing/zeroed. Dead config (`0xFFFF_FFFF`) never
/// forces an 8-byte advance and fails closed for allocated memory BARs.
pub(crate) fn classify_bar_slot(bk: Option<(u8, u64, u64, u64)>, live: u32) -> BarStep {
    let hw_64 = live_bar_is_64bit_mem(live);
    match bk {
        None => BarStep {
            advance: if hw_64 { 8 } else { 4 },
            is_64: hw_64,
            type_ok: true,
        },
        Some((res_type, _base, _len, gran)) if res_type == 0 => {
            let is_64 = gran == 64 || hw_64;
            let type_ok = if gran == 64 {
                hw_64
            } else {
                live != 0xFFFF_FFFF && (live & 1) == 0
            };
            BarStep {
                advance: if is_64 { 8 } else { 4 },
                is_64,
                type_ok,
            }
        }
        Some(_) => BarStep {
            advance: 4,
            is_64: false,
            type_ok: true,
        },
    }
}
