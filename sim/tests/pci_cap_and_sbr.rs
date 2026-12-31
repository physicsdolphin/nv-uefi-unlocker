//! Host-side tests for `loader/src/pci_cap_core.rs` via `#[path]`.
//!
//! Exercises the exact PCI capability-list walker, PCIe Root Port detector,
//! pre-SBR sibling predicate, and fail-closed sibling detachment gate compiled
//! into the UEFI loader.

#[path = "../../loader/src/pci_cap_core.rs"]
mod pci_cap_core;

use pci_cap_core::{
    find_cap, is_sbr_sibling, pcie_cap_info, pcie_cap_v2_info_unchecked_status, pcie_is_root_port,
    sbr_sibling_detached, PcieCapInfo, SiblingDisconnectStatus, CAP_ID_PCIE, CAP_ID_PM,
};
use std::collections::BTreeMap;

/// Build a fake 256-byte PCI config DWORD table with `STATUS.CAP_LIST = 1`
/// and `CAP_PTR` pointing to `first_cap`.
fn cfg_with_caps(first_cap: u8, dwords: &[(u8, u32)]) -> BTreeMap<u8, u32> {
    let mut m = BTreeMap::new();
    // 0x04: COMMAND=0x0007 | STATUS=0x0010 (CAP_LIST bit set)
    m.insert(0x04, 0x0010_0007);
    m.insert(0x34, u32::from(first_cap));
    for &(off, val) in dwords {
        m.insert(off, val);
    }
    m
}

fn reader(m: &BTreeMap<u8, u32>) -> impl FnMut(u8) -> Option<u32> + '_ {
    move |off| m.get(&off).copied().or(Some(0))
}

fn cap_header(id: u8, next: u8, version: u8, port_type: u8) -> u32 {
    u32::from(id)
        | (u32::from(next) << 8)
        | (u32::from(version & 0x0f) << 16)
        | (u32::from(port_type & 0x0f) << 20)
}

#[test]
fn pcie_root_port_accepted_v1_v2_and_chained() {
    // Direct v2 Root Port (Type 4) at 0x40.
    let cfg = cfg_with_caps(0x40, &[(0x40, cap_header(CAP_ID_PCIE, 0x00, 2, 4))]);
    assert!(pcie_is_root_port(reader(&cfg)));
    assert_eq!(
        pcie_cap_info(reader(&cfg)),
        Some(PcieCapInfo { offset: 0x40, version: 2, port_type: 4 })
    );

    // Chained: PM (0x01) @ 0x40 -> MSI (0x05) @ 0x50 -> PCIe v1 Root Port @ 0x90.
    let cfg = cfg_with_caps(
        0x40,
        &[
            (0x40, cap_header(CAP_ID_PM, 0x50, 0, 0)),
            (0x50, cap_header(0x05, 0x90, 0, 0)),
            (0x90, cap_header(CAP_ID_PCIE, 0x00, 1, 4)),
        ],
    );
    assert_eq!(find_cap(reader(&cfg), CAP_ID_PM).map(|(o, _)| o), Some(0x40));
    assert!(pcie_is_root_port(reader(&cfg)));
    // v1 must be rejected by the v2+ CMP helper, while accepted by pcie_is_root_port.
    assert_eq!(pcie_cap_v2_info_unchecked_status(reader(&cfg)), None);
}

#[test]
fn switch_dsp_usp_endpoint_and_pci_bridge_rejected_as_root_port() {
    // Switch Upstream Port (Type 5), Switch Downstream Port (Type 6),
    // Endpoint (Type 0), PCIe-to-PCI bridge (Type 7) all rejected.
    for port_type in [0u8, 1, 5, 6, 7, 8, 9, 10] {
        let cfg = cfg_with_caps(0x60, &[(0x60, cap_header(CAP_ID_PCIE, 0x00, 2, port_type))]);
        assert!(
            !pcie_is_root_port(reader(&cfg)),
            "port_type {port_type:#x} must not be classified as Root Port"
        );
    }

    // Legacy PCI-only bridge: STATUS.CAP_LIST = 0, even if 0x34/0x40 contain junk.
    let mut legacy = cfg_with_caps(0x40, &[(0x40, cap_header(CAP_ID_PCIE, 0x00, 2, 4))]);
    legacy.insert(0x04, 0x0000_0007); // CAP_LIST cleared
    assert!(!pcie_is_root_port(reader(&legacy)));
    assert_eq!(find_cap(reader(&legacy), CAP_ID_PCIE), None);

    // Bridge with capability list containing only PM + MSI (no PCIe cap).
    let no_pcie = cfg_with_caps(
        0x40,
        &[
            (0x40, cap_header(CAP_ID_PM, 0x50, 0, 0)),
            (0x50, cap_header(0x05, 0x00, 0, 0)),
        ],
    );
    assert!(!pcie_is_root_port(reader(&no_pcie)));
}

#[test]
fn malformed_dead_and_cyclic_capability_lists_rejected() {
    // Self-loop: 0x40 -> 0x40.
    let self_loop = cfg_with_caps(0x40, &[(0x40, cap_header(CAP_ID_PM, 0x40, 0, 0))]);
    assert!(!pcie_is_root_port(reader(&self_loop)));
    assert_eq!(find_cap(reader(&self_loop), CAP_ID_PCIE), None);

    // 2-node cycle: 0x40 -> 0x50 -> 0x40.
    let two_cycle = cfg_with_caps(
        0x40,
        &[
            (0x40, cap_header(CAP_ID_PM, 0x50, 0, 0)),
            (0x50, cap_header(0x05, 0x40, 0, 0)),
        ],
    );
    assert!(!pcie_is_root_port(reader(&two_cycle)));

    // Out-of-range pointer (< 0x40) and misaligned pointer (0x42).
    let low_ptr = cfg_with_caps(0x20, &[(0x20, cap_header(CAP_ID_PCIE, 0x00, 2, 4))]);
    assert!(!pcie_is_root_port(reader(&low_ptr)));

    let misaligned = cfg_with_caps(0x42, &[(0x42, cap_header(CAP_ID_PCIE, 0x00, 2, 4))]);
    assert!(!pcie_is_root_port(reader(&misaligned)));

    // All-ones (dead device) at 0x04, 0x34, or cap header.
    let mut dead_status = BTreeMap::new();
    dead_status.insert(0x04, u32::MAX);
    assert!(!pcie_is_root_port(reader(&dead_status)));

    let mut dead_ptr = cfg_with_caps(0x40, &[]);
    dead_ptr.insert(0x34, u32::MAX);
    assert!(!pcie_is_root_port(reader(&dead_ptr)));

    let dead_hdr = cfg_with_caps(0x40, &[(0x40, u32::MAX)]);
    assert!(!pcie_is_root_port(reader(&dead_hdr)));

    // Firmware read error (None) fails closed.
    assert!(!pcie_is_root_port(|_| None));
}

#[test]
fn sbr_sibling_predicate_scopes_strictly_to_target_device() {
    let target = (0, 0x18, 0, 0);

    // Target GPU function itself is excluded.
    assert!(!is_sbr_sibling(target, (0, 0x18, 0, 0)));

    // Sibling functions on the same multi-function GPU (HDA fn1, xHCI fn2, UCSI fn3).
    assert!(is_sbr_sibling(target, (0, 0x18, 0, 1)));
    assert!(is_sbr_sibling(target, (0, 0x18, 0, 2)));
    assert!(is_sbr_sibling(target, (0, 0x18, 0, 3)));

    // Other device on same bus, peer GPU/NVMe behind a PCIe switch on another
    // bus, parent bridge, and other PCI segments are all excluded.
    assert!(!is_sbr_sibling(target, (0, 0x18, 1, 0)));
    assert!(!is_sbr_sibling(target, (0, 0x17, 0, 0)));
    assert!(!is_sbr_sibling(target, (0, 0x3b, 0, 2)));
    assert!(!is_sbr_sibling(target, (1, 0x18, 0, 2)));
}

#[test]
fn sbr_sibling_detach_gate_fails_closed() {
    // Detached AND proven exclusive-claimable.
    assert!(sbr_sibling_detached(SiblingDisconnectStatus::Success, true));
    assert!(sbr_sibling_detached(SiblingDisconnectStatus::NotFound, true));

    // Any remaining BY_DRIVER holder fails closed even if DisconnectController
    // returned Success or NotFound.
    assert!(!sbr_sibling_detached(SiblingDisconnectStatus::Success, false));
    assert!(!sbr_sibling_detached(SiblingDisconnectStatus::NotFound, false));

    // Any hard DisconnectController error fails closed regardless of probe.
    assert!(!sbr_sibling_detached(SiblingDisconnectStatus::Error, true));
    assert!(!sbr_sibling_detached(SiblingDisconnectStatus::Error, false));
}
