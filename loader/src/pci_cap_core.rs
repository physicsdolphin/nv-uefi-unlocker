//! Pure, host-testable PCI capability-list walking and pre-SBR sibling
//! detachment helpers.
//!
//! Shared between the UEFI loader (`pci.rs`, `platform.rs`, `revive.rs`,
//! `cmp_fuse_core.rs`, `cmp_fuse_host.rs`) and host-side `sim` tests via
//! `#[path = "../../loader/src/pci_cap_core.rs"]`. Zero UEFI dependencies;
//! GPL-2.0-only.

#![allow(dead_code)]

/// PCI Capability ID for Power Management (`0x01`).
pub const CAP_ID_PM: u8 = 0x01;

/// PCI Capability ID for PCI Express (`0x10`).
pub const CAP_ID_PCIE: u8 = 0x10;

/// PCI Express Capabilities Register Device/Port Type value for a Root Port
/// of a PCIe Root Complex (PCIe Base Spec, cap+0x02 bits `[7:4]`).
pub const PCIE_PORT_TYPE_ROOT_PORT: u8 = 0x4;

/// Decoded header fields of the PCI Express Capability (`ID 0x10`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PcieCapInfo {
    /// Byte offset of the capability header inside standard 256-byte PCI
    /// config space (`0x40..=0xfc`, DWORD-aligned).
    pub offset: u8,
    /// PCIe Capability Version (cap+0x02 bits `[3:0]`, typically 1 or 2).
    pub version: u8,
    /// Device/Port Type (cap+0x02 bits `[7:4]`; `4` = Root Port, `5` =
    /// Switch Upstream Port, `6` = Switch Downstream Port).
    pub port_type: u8,
}

/// Walk the legacy PCI capability list starting at config offset `0x34`
/// without checking `STATUS.CAP_LIST`.
///
/// Enforces:
/// - range `0x40..=0xfc` and DWORD alignment (`offset & 3 == 0`);
/// - cycle guard via a 64-bit `seen` bitmap (one bit per DWORD in `0x00..0x100`)
///   plus a 48-step bound;
/// - all-ones (`u32::MAX`) and `None` read rejection.
///
/// Returns `Some((offset, header_dword))` for the first capability whose ID
/// matches `target_id`.
pub fn find_cap_unchecked_status<F>(mut read_u32: F, target_id: u8) -> Option<(u8, u32)>
where
    F: FnMut(u8) -> Option<u32>,
{
    let cap_ptr = read_u32(0x34)?;
    if cap_ptr == u32::MAX {
        return None;
    }
    let mut offset = (cap_ptr & 0xff) as u8;
    let mut seen = 0u64;
    for _ in 0..48 {
        if offset == 0 {
            break;
        }
        if !(0x40..=0xfc).contains(&offset) || offset & 3 != 0 {
            return None;
        }
        let bit = 1u64 << (offset / 4);
        if seen & bit != 0 {
            return None;
        }
        seen |= bit;
        let header = read_u32(offset)?;
        if header == u32::MAX {
            return None;
        }
        if (header & 0xff) as u8 == target_id {
            return Some((offset, header));
        }
        offset = ((header >> 8) & 0xff) as u8;
    }
    None
}

/// Walk the legacy PCI capability list after verifying `STATUS.CAP_LIST`
/// (`0x06` bit 4, i.e. DWORD `0x04` bit 20).
///
/// Rejects legacy PCI-only devices without a capability list and dead
/// (`u32::MAX`) devices before touching `0x34`.
pub fn find_cap<F>(mut read_u32: F, target_id: u8) -> Option<(u8, u32)>
where
    F: FnMut(u8) -> Option<u32>,
{
    let cmd_status = read_u32(0x04)?;
    if cmd_status == u32::MAX {
        return None;
    }
    let status = (cmd_status >> 16) as u16;
    if status & 0x0010 == 0 {
        return None;
    }
    find_cap_unchecked_status(read_u32, target_id)
}

/// Decode PCIe Capability (`ID 0x10`) version and Device/Port Type after
/// checking `STATUS.CAP_LIST`.
pub fn pcie_cap_info<F>(read_u32: F) -> Option<PcieCapInfo>
where
    F: FnMut(u8) -> Option<u32>,
{
    let (offset, header) = find_cap(read_u32, CAP_ID_PCIE)?;
    Some(PcieCapInfo {
        offset,
        version: ((header >> 16) & 0x0f) as u8,
        port_type: ((header >> 20) & 0x0f) as u8,
    })
}

/// Decode a PCIe v2+ Capability (`ID 0x10`, `version >= 2`, `offset <= 0xcc`
/// so Link Control 2 at `cap+0x30` fits in standard 256-byte config space)
/// without requiring `STATUS.CAP_LIST` (used by `cmp_fuse_core` /
/// `cmp_fuse_host` to match their existing minimal config-space contract).
pub fn pcie_cap_v2_info_unchecked_status<F>(read_u32: F) -> Option<PcieCapInfo>
where
    F: FnMut(u8) -> Option<u32>,
{
    let (offset, header) = find_cap_unchecked_status(read_u32, CAP_ID_PCIE)?;
    let version = ((header >> 16) & 0x0f) as u8;
    if offset > 0xcc || version < 2 {
        return None;
    }
    Some(PcieCapInfo {
        offset,
        version,
        port_type: ((header >> 20) & 0x0f) as u8,
    })
}

/// Return `true` when the device exposes a valid PCI Express Capability
/// (`ID 0x10`, `STATUS.CAP_LIST == 1`) with Device/Port Type `0x4`
/// (Root Port of a PCIe Root Complex).
///
/// Rejects Switch Upstream Ports (`0x5`), Switch Downstream Ports (`0x6`),
/// legacy PCI bridges (no CapList / no `0x10`), endpoints (`0x0`), and
/// malformed/cyclic capability lists.
pub fn pcie_is_root_port<F>(read_u32: F) -> bool
where
    F: FnMut(u8) -> Option<u32>,
{
    pcie_cap_info(read_u32).is_some_and(|c| c.port_type == PCIE_PORT_TYPE_ROOT_PORT)
}

/// Return `true` when `candidate` is a sibling PCI function on the same
/// multi-function device as `target` (`(seg, bus, dev, fun)`).
///
/// Strictly excludes the target function itself, other devices on the same
/// bus, peer buses behind a PCIe switch, and other segments.
pub const fn is_sbr_sibling(
    target: (usize, usize, usize, usize),
    candidate: (usize, usize, usize, usize),
) -> bool {
    candidate.0 == target.0
        && candidate.1 == target.1
        && candidate.2 == target.2
        && candidate.3 != target.3
}

/// Classification of UEFI `DisconnectController` status for pre-SBR sibling
/// teardown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiblingDisconnectStatus {
    /// `EFI_SUCCESS` — bound drivers stopped (or EDK2 no-driver-bound path).
    Success,
    /// `EFI_NOT_FOUND` — no UEFI driver was managing the sibling handle.
    NotFound,
    /// Any other error status (e.g., `EFI_DEVICE_ERROR`, `EFI_ACCESS_DENIED`).
    Error,
}

/// Fail-closed acceptance gate for pre-SBR sibling driver detachment.
///
/// Requires BOTH a non-failing disconnect status (`Success` or `NotFound`)
/// AND positive detachment proof (`exclusive_probe_ok == true`, i.e. a
/// transient `OpenProtocol(Exclusive)` probe succeeded, proving no driver
/// still holds `BY_DRIVER` on the sibling `PciIo` handle).
pub const fn sbr_sibling_detached(
    disconnect_status: SiblingDisconnectStatus,
    exclusive_probe_ok: bool,
) -> bool {
    matches!(
        disconnect_status,
        SiblingDisconnectStatus::Success | SiblingDisconnectStatus::NotFound
    ) && exclusive_probe_ok
}
