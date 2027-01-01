//! PCI platform resource-window model.
//!
//! Why this crate exists: the ReBAR feature historically only wrote the
//! GPU-side capability/advertise/select registers and left the actual
//! placement to Windows. The field evidence (TU106 rounds 15/16/19,
//! B550I #315, D#324) shows the binding constraints are the platform
//! windows and the *demand* the advertisement creates:
//!
//! - `pci.sys` places the **largest advertised size, aligned** - not the
//!   selected size. Advertise 64 GiB on a 64 GiB pool and the demand is
//!   the whole pool: Code 12.
//! - usable size <= min(advertised top, largest power-of-two factor of
//!   the BAR1 base, parent-bridge window capacity, largest free aligned
//!   hole in the pool).
//! - a BAR1 base below 4 GiB is not moved by Windows when only the
//!   advertisement grows (D#324: Code 43); the base must come from
//!   firmware/BIOS for a large aperture.
//!
//! This crate is the pure, host-testable half: ACPI/EFI descriptor
//! decode, a static `_CRS` locator, occupancy/free-hole math, and the
//! rung planner that turns `(requested select, requested advertise)` into
//! `(fitting select, fitting advertise, limiting factor)`. The UEFI side
//! (loader/src/platform.rs) feeds it config-space windows and the `_CRS`
//! hint; `sim` and host tests exercise the exact code.
//!
//! GPL-2.0-only, no_std + alloc (the `txini`/`romcore` pattern).

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod bridge;
pub mod crs;
pub mod desc;
pub mod gcd;
pub mod map;
pub mod plan;
pub mod rebar;
pub mod reclaim;
pub mod witness;

pub use bridge::{
    bridge_chain_indices, chain_root_reachable, chain_topology_valid, encode_prefetch_window,
    match_root_bridge_bus, mem_window, prefetch_window, root_bridge_match_allowed, BridgeNode,
    RootBridgeBusMatch,
};
pub use crs::{best_static_crs, Confidence, CrsFind};
pub use desc::{
    parse_efi_descriptor, parse_efi_descriptor_list, parse_template, parse_template_checked,
    MemKind, ResType, Resource, TemplateParse,
};
pub use gcd::{classify_pool, GcdDescriptor, PoolState};
pub use map::{
    aligned_hole, free_holes, largest_hole, largest_pow2_factor, merge_windows, Window,
};
pub use plan::{plan_placement, plan_rung, ExpandPlan, Limit, Placement, PlanInput, RungPlan};
pub use rebar::{decode_turing_local_memory_range, pair_for_vram_mib};

/// 1 MiB in bytes - the size_idx unit (aperture = 1 MiB << idx).
pub const MIB: u64 = 1 << 20;

/// 4 GiB - the Above-4G boundary.
pub const FOUR_GIB: u64 = 4 << 30;

/// `1 MiB << idx` (the ReBAR control and CFG size index domain).
pub const fn aperture_from_idx(idx: u8) -> u64 {
    MIB << idx
}

/// Largest size_idx whose aperture fits in `size`, or None.
pub fn idx_for_size(size: u64) -> Option<u8> {
    if size < MIB {
        return None;
    }
    let mut idx = 0u8;
    let mut s = MIB;
    while s <= size && idx < 63 {
        if s == size {
            return Some(idx);
        }
        s <<= 1;
        idx += 1;
    }
    None
}

/// Advertise field -> top size_idx: field v opens a top of `v + 6`
/// (TU106 round-10 field map: 9 = 32 GiB, 13 = 512 GiB).
pub const fn top_idx_from_adv(adv: u8) -> u8 {
    adv.saturating_add(6)
}

/// Top size_idx -> advertise field (inverse of `top_idx_from_adv`).
pub const fn adv_from_top_idx(top: u8) -> u8 {
    top.saturating_sub(6)
}
