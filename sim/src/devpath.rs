//! UEFI device-path ownership match: reference implementation + shape tests.
//!
//! `loader/src/tx_detach.rs::path_belongs_to` must stay textually identical
//! to [`path_belongs_to`] here (loader is UEFI-target-only and cannot run
//! host tests; sim is the test bench).
//!
//! The shapes below are the real-world instances, not inventions:
//! - the 28/36-byte dGPU/GOP pair from the TU106 1f07 regression log of
//!   2026-10-28 (GOP-TOPOLOGY: 36 B present, gone after the GPU PCI
//!   disconnect, back after reconnect) - the raw byte-prefix compare judged
//!   the dGPU's own GOP "foreign";
//! - the issue #14 flip board and the ASUS Z790 2803 report, same mechanism;
//! - the multi-GPU negative cases the check exists for (other cards' GOPs
//!   must stay untouched so their consoles stay alive).

/// The loader's ownership test. Parent's node sequence (its END excluded)
/// must appear byte-exact at the same offsets in the child. A malformed
/// node (length < 4 or past the buffer) ends the parent walk.
pub fn path_belongs_to(parent: &[u8], child: &[u8]) -> bool {
    let mut body = 0usize;
    let mut nodes = 0usize;
    let mut i = 0usize;
    while i + 4 <= parent.len() {
        let len = u16::from_le_bytes([parent[i + 2], parent[i + 3]]) as usize;
        if len < 4 || i + len > parent.len() || parent[i] == 0x7f {
            break;
        }
        body = i + len;
        nodes += 1;
        i += len;
    }
    if nodes == 0 {
        return false;
    }
    child.len() >= body && child[..body] == parent[..body]
}

/// Strict byte length of a device path's complete nodes before its END
/// node; 0 for empty, END-only, missing-END or malformed paths.
/// Reference implementation + shape tests: sim/src/devpath.rs.
fn dp_body_len(path: &[u8]) -> usize {
    let mut i = 0usize;
    while i + 4 <= path.len() {
        let len = u16::from_le_bytes([path[i + 2], path[i + 3]]) as usize;
        if len < 4 || i + len > path.len() {
            return 0;
        }
        if path[i] == 0x7f {
            return i;
        }
        i += len;
    }
    0
}

/// Validate an END_ENTIRE node (type 0x7f, subtype 0xff, length 4) at `off`.
fn is_end_node_at(path: &[u8], off: usize) -> bool {
    off + 4 <= path.len()
        && path[off] == 0x7f
        && path[off + 1] == 0xff
        && u16::from_le_bytes([path[off + 2], path[off + 3]]) as usize == 4
}

/// Validate a RelativeOffsetRange node (media type 0x04 / subtype 0x08,
/// fixed length 24 bytes) at `off`.
fn relative_offset_node_at(path: &[u8], off: usize) -> bool {
    off + 24 <= path.len()
        && path[off] == 0x04
        && path[off + 1] == 0x08
        && u16::from_le_bytes([path[off + 2], path[off + 3]]) as usize == 24
}

/// `full` = a complete PCI device path's nodes + END, with the END replaced
/// by exactly one 24-byte RelativeOffsetRange node followed by END_ENTIRE.
/// PciBus uses this shape for an option-ROM image's LoadedImageDevicePath.
/// Reference implementation + shape tests: sim/src/devpath.rs.
pub fn rom_node_follows(pci_path: &[u8], full: &[u8]) -> bool {
    let body = dp_body_len(pci_path);
    body > 0
        && path_belongs_to(pci_path, full)
        && relative_offset_node_at(full, body)
        && full.len() == body + 24 + 4
        && is_end_node_at(full, body + 24)
}

/// Validate the `LoadedImage.file_path` fallback shape for an option-ROM
/// driver: exactly one 24-byte RelativeOffsetRange node followed by
/// END_ENTIRE. Reference implementation + shape tests: sim/src/devpath.rs.
pub fn rom_file_path_matches(file_path: &[u8]) -> bool {
    file_path.len() == 24 + 4
        && relative_offset_node_at(file_path, 0)
        && is_end_node_at(file_path, 24)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ACPI HID node (type 0x02, subtype 0x01, 12 bytes).
    fn acpi(hid: u32, uid: u32) -> Vec<u8> {
        let mut n = vec![0x02, 0x01, 0x0c, 0x00];
        n.extend_from_slice(&hid.to_le_bytes());
        n.extend_from_slice(&uid.to_le_bytes());
        n
    }

    /// PCI node (type 0x01, subtype 0x01, 6 bytes).
    fn pci(dev: u8, func: u8) -> Vec<u8> {
        vec![0x01, 0x01, 0x06, 0x00, dev, func]
    }

    /// ACPI ADR node (type 0x82, subtype 0x01, 8 bytes) - the display node
    /// NVIDIA GOP child handles carry in place of the PCI path's END node.
    fn acpi_adr(adr: u32) -> Vec<u8> {
        let mut n = vec![0x82, 0x01, 0x08, 0x00];
        n.extend_from_slice(&adr.to_le_bytes());
        n
    }

    /// END_ENTIRE node.
    fn end() -> Vec<u8> {
        vec![0x7f, 0xff, 0x04, 0x00]
    }

    /// RelativeOffsetRange node (media type 0x04 / subtype 0x08, 24 bytes).
    fn relative_offset() -> Vec<u8> {
        let mut n = vec![0x04, 0x08, 0x18, 0x00];
        n.extend_from_slice(&0u32.to_le_bytes()); // reserved
        n.extend_from_slice(&0u64.to_le_bytes()); // starting offset
        n.extend_from_slice(&0x1000u64.to_le_bytes()); // ending offset
        n
    }

    /// Replace a PCI path's END with RelativeOffsetRange + END_ENTIRE.
    fn rom_path_for(pci_path: &[u8]) -> Vec<u8> {
        let mut full = pci_path.to_vec();
        full.truncate(full.len() - 4); // drop END
        full.extend_from_slice(&relative_offset());
        full.extend_from_slice(&end());
        full
    }

    fn chain(nodes: &[&[u8]]) -> Vec<u8> {
        nodes.concat()
    }

    /// dGPU 01:00.0 PCI handle path: ACPI + Pci(0x1,0) + Pci(0x0,0) + END.
    fn dgpu_parent() -> Vec<u8> {
        chain(&[&acpi(0x0a03, 0), &pci(0x01, 0x00), &pci(0x00, 0x00), &end()])
    }

    #[test]
    fn tu106_regression_shape_gop_child_with_acpi_adr() {
        // The exact shape from the 2026-10-28 TU106 log: the raw byte-prefix
        // compare failed because child[24..28] is the AcpiAdr header where
        // the parent has its END node.
        let parent = dgpu_parent();
        let gop = chain(&[
            &acpi(0x0a03, 0),
            &pci(0x01, 0x00),
            &pci(0x00, 0x00),
            &acpi_adr(0),
            &end(),
        ]);
        assert_eq!(parent.len(), 28);
        assert_eq!(gop.len(), 36);
        assert!(path_belongs_to(&parent, &gop));
        // The old raw byte-prefix compare, for the record:
        assert!(!(gop.len() >= parent.len() && gop[..parent.len()] == parent[..]));
    }

    #[test]
    fn identical_path_belongs() {
        let parent = dgpu_parent();
        assert!(path_belongs_to(&parent, &parent.clone()));
    }

    #[test]
    fn multi_node_extension_belongs() {
        let parent = dgpu_parent();
        let gop = chain(&[
            &acpi(0x0a03, 0),
            &pci(0x01, 0x00),
            &pci(0x00, 0x00),
            &acpi_adr(0),
            &pci(0xff, 0xfe),
            &end(),
        ]);
        assert!(path_belongs_to(&parent, &gop));
    }

    #[test]
    fn other_gpu_gop_stays_foreign() {
        // Second dGPU at 04:00.0 - the multi-GPU case the check exists for.
        let parent = dgpu_parent();
        let other = chain(&[
            &acpi(0x0a03, 0),
            &pci(0x04, 0x00),
            &pci(0x00, 0x00),
            &acpi_adr(0),
            &end(),
        ]);
        assert!(!path_belongs_to(&parent, &other));
    }

    #[test]
    fn igpu_gop_stays_foreign() {
        // iGPU at 00:02.0 (8086:3e9b on the TU106 regression machine).
        let parent = dgpu_parent();
        let igpu = chain(&[&acpi(0x0a03, 0), &pci(0x02, 0x00), &acpi_adr(0), &end()]);
        assert!(!path_belongs_to(&parent, &igpu));
    }

    #[test]
    fn child_shorter_than_parent_is_foreign() {
        let parent = dgpu_parent();
        let truncated = chain(&[&acpi(0x0a03, 0), &pci(0x01, 0x00), &end()]);
        assert!(!path_belongs_to(&parent, &truncated));
    }

    #[test]
    fn pathless_parent_is_foreign() {
        assert!(!path_belongs_to(&end(), &dgpu_parent()));
        assert!(!path_belongs_to(&[], &dgpu_parent()));
    }

    #[test]
    fn malformed_parent_node_ends_walk() {
        // A node declaring length 2 is malformed; the walk stops before it
        // and the complete-node prefix (here: nothing) is unmatched.
        let broken = vec![0x01, 0x01, 0x02, 0x00, 0x00, 0x00];
        assert!(!path_belongs_to(&broken, &dgpu_parent()));
        // One good node then a malformed one: the good prefix still owns a
        // child carrying it.
        let semi = chain(&[&pci(0x01, 0x00), &broken, &end()]);
        let child = chain(&[&pci(0x01, 0x00), &pci(0x00, 0x00), &end()]);
        assert!(path_belongs_to(&semi, &child));
    }

    #[test]
    fn tampered_middle_byte_is_foreign() {
        let parent = dgpu_parent();
        let mut tampered = chain(&[
            &acpi(0x0a03, 0),
            &pci(0x01, 0x00),
            &pci(0x00, 0x00),
            &acpi_adr(0),
            &end(),
        ]);
        tampered[13] ^= 0x01; // flip a byte inside the first PCI node
        assert!(!path_belongs_to(&parent, &tampered));
    }

    #[test]
    fn rom_node_follows_accepts_option_rom_shape_and_bridges() {
        let parent = dgpu_parent();
        let full = rom_path_for(&parent);
        assert_eq!(relative_offset().len(), 24);
        assert!(rom_node_follows(&parent, &full));

        // A multi-hop bridge path (root port + bridge + GPU) has the same
        // strict RelativeOffsetRange + END suffix requirement.
        let bridged = chain(&[
            &acpi(0x0a03, 0),
            &pci(0x01, 0x00),
            &pci(0x1c, 0x00),
            &pci(0x00, 0x00),
            &end(),
        ]);
        let bridged_full = rom_path_for(&bridged);
        assert!(rom_node_follows(&bridged, &bridged_full));
        // A different bridge/GPU prefix must not match.
        let other_bridge = chain(&[
            &acpi(0x0a03, 0),
            &pci(0x01, 0x00),
            &pci(0x1d, 0x00),
            &pci(0x00, 0x00),
            &end(),
        ]);
        assert!(!rom_node_follows(&other_bridge, &bridged_full));
    }

    #[test]
    fn rom_node_follows_rejects_short_wrong_and_trailing_paths() {
        let parent = dgpu_parent();
        let body = &parent[..parent.len() - 4];
        assert!(!rom_node_follows(&[], &rom_path_for(&parent)));
        assert!(!rom_node_follows(&end(), &rom_path_for(&parent)));
        // Parent ending after valid nodes but with no END node.
        assert!(!rom_node_follows(body, &rom_path_for(&parent)));
        // Malformed parent node length (< 4).
        let broken = vec![0x01, 0x01, 0x02, 0x00, 0x00, 0x00];
        assert!(!rom_node_follows(&broken, &rom_path_for(&parent)));

        // Short RelativeOffsetRange node (declared 12 bytes, not 24).
        let mut short_rel = body.to_vec();
        short_rel.extend_from_slice(&[0x04, 0x08, 0x0c, 0x00, 0, 0, 0, 0, 0, 0, 0, 0]);
        short_rel.extend_from_slice(&end());
        assert!(!rom_node_follows(&parent, &short_rel));

        // Wrong subtype.
        let mut wrong_subtype = rom_path_for(&parent);
        wrong_subtype[body.len() + 1] = 0x09;
        assert!(!rom_node_follows(&parent, &wrong_subtype));

        // Missing END after the RelativeOffsetRange node.
        let full = rom_path_for(&parent);
        assert!(!rom_node_follows(&parent, &full[..full.len() - 4]));
        // Extra byte after END.
        let mut trailing = full.clone();
        trailing.push(0x00);
        assert!(!rom_node_follows(&parent, &trailing));
        // Wrong PCI prefix.
        let other = chain(&[&acpi(0x0a03, 0), &pci(0x04, 0x00), &pci(0x00, 0x00), &end()]);
        assert!(!rom_node_follows(&parent, &rom_path_for(&other)));
    }

    #[test]
    fn rom_file_path_fallback_requires_relative_offset_and_end() {
        let mut valid = relative_offset();
        valid.extend_from_slice(&end());
        assert_eq!(valid.len(), 28);
        assert!(rom_file_path_matches(&valid));
        assert!(!rom_file_path_matches(&[]));

        // Node length must be exactly 24, not merely bytes 0x04/0x08.
        let mut short = valid.clone();
        short[2] = 0x0c;
        assert!(!rom_file_path_matches(&short));
        // Following node must be a complete END_ENTIRE node.
        let mut no_end = valid.clone();
        no_end.truncate(24);
        assert!(!rom_file_path_matches(&no_end));
        let mut bad_end = valid.clone();
        bad_end[27] = 0x08;
        assert!(!rom_file_path_matches(&bad_end));
        // No trailing bytes after END.
        let mut trailing = valid.clone();
        trailing.push(0x00);
        assert!(!rom_file_path_matches(&trailing));
        // Wrong type/subtype.
        let mut wrong = valid.clone();
        wrong[0] = 0x03;
        assert!(!rom_file_path_matches(&wrong));
    }
}
