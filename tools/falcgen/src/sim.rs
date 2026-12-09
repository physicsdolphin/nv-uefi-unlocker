//! The `sim` command's per-family / per-grammar replay entry contract.
//!
//! `falcgen sim --family <16|20|30|40> --payload <file>` runs the family's
//! decrypted booter against a payload and prints the whole falcon
//! execution (static IMEM, initial/final DMEM, per-step asm + all 16 GPRs
//! + flags + preds + every DMEM/IO delta). The grammar is detected from
//! the payload's own fill / dispatch words so a `synth --out` product
//! needs no extra flags. The entry states mirror the pinned test
//! harnesses (tests/chain_replay.rs, tests/recipes6_probe.rs) exactly.

use std::collections::BTreeMap;

/// One replay entry contract: the hijack-entry pc/sp and the register
/// state the stock flow leaves at dispatch (the six-family lanes replay
/// post-entry-pop, so r0/r1 carry write-1's A/V read from the payload).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SimLane {
    pub name: &'static str,
    pub pc: u32,
    pub sp: u32,
    pub r0: u32,
    pub r1: u32,
    pub r3: u32,
    pub r9: u32,
}

/// Detect the payload's grammar and return its replay entry contract.
/// `p` must be a full 0xFA00-byte V67 payload (the synth --out shape).
pub fn detect_lane(family: &str, p: &[u8]) -> SimLane {
    assert!(p.len() >= 0xFA00, "detect_lane needs a 0xFA00-byte payload");
    let w = |off: usize| u32::from_le_bytes(p[off..off + 4].try_into().unwrap());
    // The fill word covers almost the whole image; recover it as the modal
    // dword (offset 0 may be a planted header, e.g. the pivot's 0x00020001).
    let mut freq: BTreeMap<u32, usize> = BTreeMap::new();
    for off in (0..p.len() - 3).step_by(4) {
        *freq.entry(w(off)).or_default() += 1;
    }
    let fill = freq.iter().max_by_key(|(_, n)| **n).map(|(v, _)| *v).unwrap_or(0);
    match family {
        "tu102" => {
            if fill == 0xCBD {
                // CMP50 stockflow pivot: fill = the 0xCBD token gadget
                SimLane { name: "pivot (CMP50 stockflow, fill 0xCBD)", pc: 0xCC8, sp: 0xF950, r0: 0, r1: 0, r3: 0, r9: 0 }
            } else if w(0xF938) == 0x6140 {
                // FF38-$r3 dispatch: entry r3 planted at 0xF938, V1@F940 A1@F944
                SimLane { name: "six FF38-$r3 (post-entry-pop)", pc: 0x10B9, sp: 0xFF50, r0: w(0xF944), r1: w(0xF940), r3: 0x6140, r9: 0x4A7 }
            } else {
                // FF40-$r2 dispatch (six-direct): V1@F944 A1@F948, 0xF938 = fill
                // The dispatch pop reads r3 from 0xF938, so r3 = fill here: the
                // write body's canary check fails (silicon: mbox0=0x47, no
                // writes, no halt). Hardcoding 0x6140 here was the blind spot
                // that let the 2026-12-09 #286 two-d27 field round miss.
                SimLane { name: "six FF40-$r2 (post-entry-pop; r3 unplanted -> canary-fail)", pc: 0x10B9, sp: 0xFF50, r0: w(0xF948), r1: w(0xF944), r3: w(0xF938), r9: 0x4A7 }
            }
        }
        "tu11x" => {
            if w(0xF938) == 0x6140 {
                // $r3 dispatch (FF38): V1@F940 A1@F944. This is both the
                // V67 fill-sled ss golden's live frame AND the six/four
                // entry after the 2026-12-09 #286 re-anchor (the FF40-$r2
                // layout was falsified on silicon: r3=fill -> canary fail).
                // Post-live-frame-pop: sp advances one 0x18 stride to 0xFF50.
                SimLane { name: "$r3 dispatch (V67 fill-sled / FF38, post-live-frame-pop)", pc: 0x10B9, sp: 0xFF50, r0: w(0xF944), r1: w(0xF940), r3: 0x6140, r9: 0x4A7 }
            } else {
                // six/four FF40-$r2 dispatch: V1@F944 A1@F948, 0xF938 = fill.
                // r3 is the popped 0xF938 word (fill), not 0x6140: the body
                // takes the canary-fail path (mbox0=0x47) exactly as on
                // silicon. This branch is kept to reproduce the falsified
                // lane, not as a runnable payload.
                SimLane { name: "six/four FF40-$r2 (post-entry-pop; r3 unplanted -> canary-fail)", pc: 0x10B9, sp: 0xFF50, r0: w(0xF948), r1: w(0xF944), r3: w(0xF938), r9: 0x4A7 }
            }
        }
        "ga102" => {
            if w(0xF950) == 0x1110 {
                SimLane { name: "six ($r3 epilogue 0x1156)", pc: 0x1156, sp: 0xFF3C, r0: 0, r1: 0, r3: 0x6140, r9: 0x19C }
            } else {
                SimLane { name: "token/pivot (0xD44)", pc: 0xD44, sp: 0xFF3C, r0: 0, r1: 0, r3: 0, r9: 0 }
            }
        }
        "ad102" => {
            if w(0xF950) == 0x257E {
                SimLane { name: "six/four (writer tail 0x25C4)", pc: 0x25C4, sp: 0xFF3C, r0: 0, r1: 0, r3: 0x6140, r9: 0x19C }
            } else {
                SimLane { name: "token/pivot/dive (0x33FC)", pc: 0x33FC, sp: 0xFF40, r0: 0, r1: 0, r3: 0, r9: 0 }
            }
        }
        other => panic!("detect_lane: unknown family '{other}'"),
    }
}

/// Map a `--family` selector (series number or family name) to the
/// canonical family key used by the synth / asset loaders.
pub fn family_of(family: &str) -> Option<&'static str> {
    match family.to_ascii_lowercase().as_str() {
        "16" | "tu11x" | "tu116" => Some("tu11x"),
        "20" | "tu102" | "tu106" => Some("tu102"),
        "30" | "ga102" | "ga106" | "ga100" => Some("ga102"),
        "40" | "ad102" | "ad107" => Some("ad102"),
        _ => None,
    }
}