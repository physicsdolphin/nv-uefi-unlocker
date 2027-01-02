//! Host unit tests for `loader::platform_bar_core` (issue #641).

#[path = "../../loader/src/platform_bar_core.rs"]
mod platform_bar_core;

use platform_bar_core::{classify_bar_slot, live_bar_is_64bit_mem};

#[derive(Debug, PartialEq, Eq)]
struct WalkedBar {
    idx: u8,
    off_lo: u32,
    g64: bool,
    base: u64,
    len: u64,
    type_ok: bool,
}

fn walk_device(
    bks: [Option<(u8, u64, u64, u64)>; 6],
    cfg_dwords: [u32; 6],
) -> (Vec<WalkedBar>, bool) {
    let mut off = 0x10u32;
    let mut i = 0u8;
    let mut out = Vec::new();
    let mut trusted = true;
    while i < 6 && off <= 0x24 {
        let slot = ((off - 0x10) / 4) as usize;
        let bk = bks[i as usize];
        let live = cfg_dwords[slot];
        let step = classify_bar_slot(bk, live);
        if let Some((res_type, base, len, _gran)) = bk {
            if res_type == 0 && base != 0 && len != 0 {
                if !step.type_ok {
                    trusted = false;
                }
                out.push(WalkedBar {
                    idx: i,
                    off_lo: off,
                    g64: step.is_64,
                    base,
                    len,
                    type_ok: step.type_ok,
                });
            }
        }
        off += step.advance;
        i += 1;
    }
    (out, trusted)
}

#[test]
fn issue_641_sub4g_64bit_bar0_advances_to_0x18() {
    // HP EliteDesk 800 G5 00:14.2 Intel Shared SRAM (8086:a36f):
    // Region 0: 64-bit non-prefetchable at 0xe2332000 (8 KiB) -> firmware reports gran=32
    // Region 2: 64-bit non-prefetchable at 0x4000002000 (4 KiB) -> firmware reports gran=64
    let bks = [
        Some((0, 0xE233_2000, 0x2000, 32)),
        Some((0, 0x40_0000_2000, 0x1000, 64)),
        None,
        None,
        None,
        None,
    ];
    let cfg = [
        0xE233_2004, // 0x10: BAR0 lo (64-bit mem)
        0x0000_0000, // 0x14: BAR0 hi
        0x0000_2004, // 0x18: BAR2 lo (64-bit mem)
        0x0000_0040, // 0x1c: BAR2 hi
        0x0000_0000, // 0x20
        0x0000_0000, // 0x24
    ];
    let (bars, trusted) = walk_device(bks, cfg);
    assert!(trusted);
    assert_eq!(
        bars,
        vec![
            WalkedBar {
                idx: 0,
                off_lo: 0x10,
                g64: true,
                base: 0xE233_2000,
                len: 0x2000,
                type_ok: true,
            },
            WalkedBar {
                idx: 1,
                off_lo: 0x18,
                g64: true,
                base: 0x40_0000_2000,
                len: 0x1000,
                type_ok: true,
            },
        ]
    );
}

#[test]
fn unassigned_or_missing_64bit_bar_still_advances_by_8() {
    // Missing bookkeeping on slot 0, live hardware bits say 64-bit memory BAR.
    let s_none = classify_bar_slot(None, 0x0000_0004);
    assert_eq!(s_none.advance, 8);
    assert!(s_none.is_64);
    assert!(s_none.type_ok);

    // Zero-base 64-bit BAR where firmware reports gran=32.
    let bks = [
        Some((0, 0, 0, 32)),
        Some((0, 0x40_0000_4000, 0x1000, 64)),
        None,
        None,
        None,
        None,
    ];
    let cfg = [
        0x0000_000C, // 0x10: unassigned 64-bit prefetchable mem BAR
        0x0000_0000, // 0x14: high dword
        0x0000_4004, // 0x18: next logical BAR
        0x0000_0040, // 0x1c: high dword
        0x0000_0000,
        0x0000_0000,
    ];
    let (bars, trusted) = walk_device(bks, cfg);
    assert!(trusted);
    assert_eq!(bars.len(), 1);
    assert_eq!(bars[0].off_lo, 0x18);
    assert!(bars[0].g64);
}

#[test]
fn dead_config_fails_closed_without_false_8byte_advance() {
    assert!(!live_bar_is_64bit_mem(0xFFFF_FFFF));
    let s_none = classify_bar_slot(None, 0xFFFF_FFFF);
    assert_eq!(s_none.advance, 4);
    assert!(!s_none.is_64);

    let s_mem32 = classify_bar_slot(Some((0, 0xE000_0000, 0x1000, 32)), 0xFFFF_FFFF);
    assert_eq!(s_mem32.advance, 4);
    assert!(!s_mem32.is_64);
    assert!(!s_mem32.type_ok);

    let s_mem64 = classify_bar_slot(Some((0, 0x40_0000_0000, 0x1000, 64)), 0xFFFF_FFFF);
    assert_eq!(s_mem64.advance, 8);
    assert!(s_mem64.is_64);
    assert!(!s_mem64.type_ok);
}

#[test]
fn genuine_bookkeeping_mismatch_still_refuses() {
    // gran=64 against a zero high dword or a 32-bit BAR dword must fail closed.
    let s_zero = classify_bar_slot(Some((0, 0x40_0000_2000, 0x1000, 64)), 0x0000_0000);
    assert!(!s_zero.type_ok);
    assert_eq!(s_zero.advance, 8);

    let s_32 = classify_bar_slot(Some((0, 0x40_0000_2000, 0x1000, 64)), 0xE000_0000);
    assert!(!s_32.type_ok);

    let s_io = classify_bar_slot(Some((0, 0xE000_0000, 0x1000, 32)), 0x0000_3001);
    assert!(!s_io.type_ok);
}

#[test]
fn standard_gpu_layout_walks_all_bars_accurately() {
    // 32-bit BAR0 (0x10), 64-bit BAR1 (0x14), 64-bit BAR3 (0x1c), I/O BAR5 (0x24)
    let bks = [
        Some((0, 0xD000_0000, 0x0100_0000, 32)),
        Some((0, 0x38_0000_0000, 0x4000_0000, 64)),
        Some((0, 0x38_4000_0000, 0x0200_0000, 64)),
        Some((1, 0x0000_3000, 0x80, 0)),
        None,
        None,
    ];
    let cfg = [
        0xD000_0000, // 0x10: BAR0 (32-bit mem)
        0x0000_000C, // 0x14: BAR1 lo (64-bit pref)
        0x0000_0038, // 0x18: BAR1 hi
        0x4000_000C, // 0x1c: BAR3 lo (64-bit pref)
        0x0000_0038, // 0x20: BAR3 hi
        0x0000_3001, // 0x24: BAR5 (I/O)
    ];
    let (bars, trusted) = walk_device(bks, cfg);
    assert!(trusted);
    assert_eq!(bars.len(), 3);
    assert_eq!(bars[0].off_lo, 0x10);
    assert!(!bars[0].g64);
    assert_eq!(bars[1].off_lo, 0x14);
    assert!(bars[1].g64);
    assert_eq!(bars[2].off_lo, 0x1C);
    assert!(bars[2].g64);
}
