//! Multi-level PCIe switch chain scenarios for Stage B:
//!
//!   inner bridge (DSP) -> outer bridge (USP/root port)
//!
//! The fake config model mirrors the generalized loader transaction
//! (`loader/src/rebar_place.rs`): save all bridge levels, clear GPU MSI/
//! MEM/BME, disable MSE on changed bridges outermost first, write the
//! prefetchable windows disable-first outer -> inner, read back each,
//! restore bridge commands, relocate siblings, move BAR1, restore
//! commands, then apply the XVE pair. A readback failure rolls every
//! register back and the rollback itself is verified.
//!
//! Real-hardware validation is deferred; these tests pin the planner +
//! transaction invariants (nested windows, peer preservation, zero
//! writes on refusal, full rollback).

use reswin::bridge::{encode_prefetch_window, prefetch_window};
use reswin::map::Window;
use reswin::plan::{plan_placement_chain, ChainPlacement, ChainPlan};

const GPU_CMD: u32 = 0x04;
const GPU_BAR1_LO: u32 = 0x14;
const GPU_BAR1_HI: u32 = 0x18;
const GPU_BAR3_LO: u32 = 0x1c;
const GPU_BAR3_HI: u32 = 0x20;
const BRIDGE_CMD: u32 = 0x04;
const BRIDGE_PF_LO: u32 = 0x24;
const BRIDGE_PF_BASE_HI: u32 = 0x28;
const BRIDGE_PF_LIMIT_HI: u32 = 0x2c;
const XVE_ADVERTISE: u32 = 0x0008_8610;
const XVE_SELECT: u32 = 0x0008_8bc0;

fn w(start: u64, len: u64) -> Window {
    Window::from_start_len(start, len).unwrap()
}

fn g(gib: u64) -> u64 {
    gib << 30
}

type Journal = Vec<(usize, u32, u32)>; // (target: 0 gpu, 1.. bridges inner->outer; off; val)

#[derive(Clone, Debug, PartialEq, Eq)]
struct GpuState {
    cmd: u16,
    bar1_lo: u32,
    bar1_hi: u32,
    bar3_lo: Option<u32>,
    bar3_hi: Option<u32>,
    size_idx: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct BridgeState {
    cmd: u16,
    /// Raw dword @0x24: base[15:0] | limit[15:0].
    pf_lo: u32,
    pf_base_hi: u32,
    pf_limit_hi: u32,
}

impl BridgeState {
    fn from_window(win: Window) -> Self {
        let (base_lo, limit_lo, base_hi, limit_hi) = encode_prefetch_window(win).unwrap();
        Self {
            cmd: 0x0007,
            pf_lo: (u32::from(limit_lo) << 16) | u32::from(base_lo),
            pf_base_hi: base_hi,
            pf_limit_hi: limit_hi,
        }
    }

    fn window(&self) -> Option<Window> {
        prefetch_window(
            (self.pf_lo & 0xffff) as u16,
            (self.pf_lo >> 16) as u16,
            self.pf_base_hi,
            self.pf_limit_hi,
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct State {
    gpu: GpuState,
    bridges: Vec<BridgeState>,
}

struct FakeChain {
    gpu: GpuState,
    bridges: Vec<BridgeState>,
    bar3_len: Option<u64>,
    journal: Journal,
    /// Drop the next write matching (target, offset) once, leaving the
    /// register unchanged (the readback then fails and rollback runs).
    fail_once: Option<(usize, u32)>,
}

impl FakeChain {
    fn new(bar1_base: u64, bridges: &[&[u64]], bar3: Option<(u64, u64)>) -> Self {
        let bridges = bridges
            .iter()
            .map(|dims| BridgeState::from_window(w(dims[0], dims[1])))
            .collect();
        let (bar3_lo, bar3_hi, bar3_len) = match bar3 {
            Some((base, len)) => (
                Some((base as u32) | 0xc),
                Some((base >> 32) as u32),
                Some(len),
            ),
            None => (None, None, None),
        };
        Self {
            gpu: GpuState {
                cmd: 0x0006,
                bar1_lo: (bar1_base as u32) | 0xc,
                bar1_hi: (bar1_base >> 32) as u32,
                bar3_lo,
                bar3_hi,
                size_idx: 8,
            },
            bridges,
            bar3_len,
            journal: Vec::new(),
            fail_once: None,
        }
    }

    fn snapshot(&self) -> State {
        State {
            gpu: self.gpu.clone(),
            bridges: self.bridges.clone(),
        }
    }

    fn bar3_window(&self) -> Option<Window> {
        let lo = self.gpu.bar3_lo?;
        let hi = self.gpu.bar3_hi?;
        let len = self.bar3_len?;
        Window::from_start_len(
            ((u64::from(hi)) << 32) | u64::from(lo & 0xffff_fff0),
            len,
        )
    }

    fn decoded_aperture(&self) -> Window {
        let size = 1u64 << (20 + self.gpu.size_idx);
        let base = ((u64::from(self.gpu.bar1_hi)) << 32)
            | u64::from(self.gpu.bar1_lo & 0xffff_fff0);
        w(base & !(size - 1), size)
    }

    fn contained(&self) -> bool {
        let a = self.decoded_aperture();
        let all = self
            .bridges
            .iter()
            .all(|b| b.window().is_some_and(|win| win.contains_window(&a)));
        let nested = self.bridges.windows(2).all(|pair| {
            match (pair[0].window(), pair[1].window()) {
                (Some(inner), Some(outer)) => outer.contains_window(&inner),
                _ => false,
            }
        });
        let bar3_ok = self.bar3_window().is_none_or(|b3| {
            self.bridges
                .first()
                .and_then(|b| b.window())
                .is_some_and(|innermost| innermost.contains_window(&b3))
        });
        all && nested && bar3_ok
    }

    fn write16(&mut self, target: usize, off: u32, v: u32) {
        self.journal.push((target, off, v));
        if self.fail_once == Some((target, off)) {
            self.fail_once = None;
            return;
        }
        match target {
            0 => match off {
                GPU_CMD => self.gpu.cmd = v as u16,
                _ => panic!("unexpected gpu write16 {off:#x}"),
            },
            t => {
                let b = &mut self.bridges[t - 1];
                if off == BRIDGE_CMD {
                    b.cmd = v as u16;
                } else {
                    panic!("unexpected bridge write16 {off:#x}");
                }
            }
        }
    }

    fn write32(&mut self, target: usize, off: u32, v: u32) {
        self.journal.push((target, off, v));
        if self.fail_once == Some((target, off)) {
            self.fail_once = None;
            return;
        }
        match target {
            0 => match off {
                GPU_BAR1_LO => self.gpu.bar1_lo = v,
                GPU_BAR1_HI => self.gpu.bar1_hi = v,
                GPU_BAR3_LO => self.gpu.bar3_lo = Some(v),
                GPU_BAR3_HI => self.gpu.bar3_hi = Some(v),
                XVE_ADVERTISE => {}
                XVE_SELECT => self.gpu.size_idx = ((v >> 8) & 0x1f) as u8,
                _ => panic!("unexpected gpu write32 {off:#x}"),
            },
            t => {
                let b = &mut self.bridges[t - 1];
                match off {
                    BRIDGE_PF_LO => b.pf_lo = v,
                    BRIDGE_PF_BASE_HI => b.pf_base_hi = v,
                    BRIDGE_PF_LIMIT_HI => b.pf_limit_hi = v,
                    _ => panic!("unexpected bridge write32 {off:#x}"),
                }
            }
        }
    }

    fn read16(&self, target: usize, off: u32) -> u16 {
        match target {
            0 => {
                assert_eq!(off, GPU_CMD);
                self.gpu.cmd
            }
            t => {
                let b = &self.bridges[t - 1];
                match off {
                    BRIDGE_CMD => b.cmd,
                    0x24 => (b.pf_lo & 0xffff) as u16,
                    0x26 => (b.pf_lo >> 16) as u16,
                    _ => panic!("unexpected read16 {off:#x}"),
                }
            }
        }
    }

    fn read32(&self, target: usize, off: u32) -> u32 {
        match target {
            0 => match off {
                GPU_BAR1_LO => self.gpu.bar1_lo,
                GPU_BAR1_HI => self.gpu.bar1_hi,
                GPU_BAR3_LO => self.gpu.bar3_lo.unwrap_or(0),
                GPU_BAR3_HI => self.gpu.bar3_hi.unwrap_or(0),
                _ => panic!("unexpected gpu read32 {off:#x}"),
            },
            t => {
                let b = &self.bridges[t - 1];
                match off {
                    BRIDGE_PF_LO => b.pf_lo,
                    BRIDGE_PF_BASE_HI => b.pf_base_hi,
                    BRIDGE_PF_LIMIT_HI => b.pf_limit_hi,
                    _ => panic!("unexpected bridge read32 {off:#x}"),
                }
            }
        }
    }
}

fn abort_chain(
    model: &mut FakeChain,
    saved_gpu: &GpuState,
    saved_bridges: &[BridgeState],
    changed: &[bool],
    touched: bool,
) -> Result<(), ()> {
    let ok = rollback_chain(model, saved_gpu, saved_bridges, changed, touched);
    assert!(ok, "rollback verification failed");
    Err(())
}

fn rollback_chain(
    model: &mut FakeChain,
    saved_gpu: &GpuState,
    saved_bridges: &[BridgeState],
    changed: &[bool],
    touched: bool,
) -> bool {
    let mut ok = true;
    let n = saved_bridges.len();
    if touched {
        // Quiesce every modified bridge first.
        for i in (0..n).rev().filter(|&i| changed[i]) {
            model.write16(i + 1, BRIDGE_CMD, u32::from(saved_bridges[i].cmd & !0x0002));
        }
        // Restore windows inner -> outer (reverse of write order).
        for i in 0..n {
            if !changed[i] {
                continue;
            }
            let sb = &saved_bridges[i];
            model.write32(i + 1, BRIDGE_PF_LIMIT_HI, 0);
            model.write32(i + 1, BRIDGE_PF_LO, sb.pf_lo);
            model.write32(i + 1, BRIDGE_PF_BASE_HI, sb.pf_base_hi);
            model.write32(i + 1, BRIDGE_PF_LIMIT_HI, sb.pf_limit_hi);
            if model.bridges[i].window() != sb.window() {
                ok = false;
            }
        }
    }
    // Restore relocated sibling BARs (only if they differ - a failure
    // before the relocation never touches them).
    if saved_gpu.bar3_lo.is_some()
        && (model.gpu.bar3_lo != saved_gpu.bar3_lo || model.gpu.bar3_hi != saved_gpu.bar3_hi)
    {
        model.write32(0, GPU_BAR3_HI, saved_gpu.bar3_hi.unwrap());
        model.write32(0, GPU_BAR3_LO, saved_gpu.bar3_lo.unwrap());
        if model.gpu.bar3_lo != saved_gpu.bar3_lo || model.gpu.bar3_hi != saved_gpu.bar3_hi {
            ok = false;
        }
    }
    // BAR1 restore (hi then lo), readback verified.
    model.write32(0, GPU_BAR1_HI, saved_gpu.bar1_hi);
    model.write32(0, GPU_BAR1_LO, saved_gpu.bar1_lo);
    if model.read32(0, GPU_BAR1_LO) != saved_gpu.bar1_lo
        || model.read32(0, GPU_BAR1_HI) != saved_gpu.bar1_hi
    {
        ok = false;
    }
    // Bridge commands restored, then GPU command.
    for i in (0..n).rev().filter(|&i| changed[i]) {
        model.write16(i + 1, BRIDGE_CMD, u32::from(saved_bridges[i].cmd));
        if model.read16(i + 1, BRIDGE_CMD) != saved_bridges[i].cmd {
            ok = false;
        }
    }
    model.write16(0, GPU_CMD, u32::from(saved_gpu.cmd));
    if model.read16(0, GPU_CMD) != saved_gpu.cmd {
        ok = false;
    }
    ok
}

/// Mirrors the generalized loader dance. `new_wins` equal to `old_wins`
/// means no bridge window rewrite (Move / InPlace). Returns Ok(()) only
/// when every readback verified; otherwise every register was restored
/// and Err(()) is returned.
fn dance_chain(
    model: &mut FakeChain,
    old_wins: &[Option<Window>],
    new_wins: &[Option<Window>],
    base: u64,
    reloc: &[(Window, u64)],
) -> Result<(), ()> {
    let n = model.bridges.len();
    assert_eq!(old_wins.len(), n);
    assert_eq!(new_wins.len(), n);
    let changed: Vec<bool> = old_wins
        .iter()
        .zip(new_wins.iter())
        .map(|(o, nw)| nw.is_some() && o != nw)
        .collect();
    let touched = changed.iter().any(|b| *b);

    // Planning snapshot must match live geometry before any write.
    for i in 0..n {
        if model.bridges[i].window() != old_wins[i] {
            return Err(());
        }
    }

    let saved_gpu = model.gpu.clone();
    let saved_bridges = model.bridges.clone();

    // 1. GPU decode off (MEM|BME).
    model.write16(0, GPU_CMD, u32::from(saved_gpu.cmd & !0x0006));
    if model.read16(0, GPU_CMD) & 0x0006 != 0 {
        return abort_chain(model, &saved_gpu, &saved_bridges, &changed, touched);
    }

    // 2. Bridge windows (expand tier only).
    if touched {
        // Quiesce changed bridges outermost first.
        for i in (0..n).rev().filter(|&i| changed[i]) {
            model.write16(
                i + 1,
                BRIDGE_CMD,
                u32::from(saved_bridges[i].cmd & !0x0002),
            );
            if model.read16(i + 1, BRIDGE_CMD) & 0x0002 != 0 {
                return abort_chain(model, &saved_gpu, &saved_bridges, &changed, touched);
            }
        }
        // Write windows disable-first, outermost -> innermost.
        for i in (0..n).rev().filter(|&i| changed[i]) {
            let Some(win) = new_wins[i] else {
                return abort_chain(model, &saved_gpu, &saved_bridges, &changed, touched);
            };
            let Some((base_lo, limit_lo, base_hi, limit_hi)) = encode_prefetch_window(win) else {
                return abort_chain(model, &saved_gpu, &saved_bridges, &changed, touched);
            };
            model.write32(i + 1, BRIDGE_PF_LIMIT_HI, 0);
            model.write32(
                i + 1,
                BRIDGE_PF_LO,
                (u32::from(limit_lo) << 16) | u32::from(base_lo),
            );
            model.write32(i + 1, BRIDGE_PF_BASE_HI, base_hi);
            model.write32(i + 1, BRIDGE_PF_LIMIT_HI, limit_hi);
            if model.bridges[i].window() != Some(win) {
                return abort_chain(model, &saved_gpu, &saved_bridges, &changed, touched);
            }
        }
        // Restore bridge commands (outermost -> innermost).
        for i in (0..n).rev().filter(|&i| changed[i]) {
            model.write16(i + 1, BRIDGE_CMD, u32::from(saved_bridges[i].cmd));
            if model.read16(i + 1, BRIDGE_CMD) & 0x0002 != saved_bridges[i].cmd & 0x0002 {
                return abort_chain(model, &saved_gpu, &saved_bridges, &changed, touched);
            }
        }
    }

    // 3. Sibling BAR relocations (this model has at most the GPU BAR3).
    for (old, new_base) in reloc {
        if model.bar3_window() != Some(*old) {
            return abort_chain(model, &saved_gpu, &saved_bridges, &changed, touched);
        }
        let flags = saved_gpu.bar3_lo.unwrap_or(0) & 0xf;
        model.write32(0, GPU_BAR3_HI, (*new_base >> 32) as u32);
        model.write32(0, GPU_BAR3_LO, (*new_base as u32) | flags);
        let lo = model.read32(0, GPU_BAR3_LO);
        let hi = model.read32(0, GPU_BAR3_HI);
        if lo & 0xffff_fff0 != (*new_base as u32) & 0xffff_fff0
            || hi != (*new_base >> 32) as u32
        {
            return abort_chain(model, &saved_gpu, &saved_bridges, &changed, touched);
        }
    }

    // 4. BAR1 move (high dword first).
    let flags = saved_gpu.bar1_lo & 0xf;
    model.write32(0, GPU_BAR1_HI, (base >> 32) as u32);
    model.write32(0, GPU_BAR1_LO, (base as u32) | flags);
    let rb_lo = model.read32(0, GPU_BAR1_LO);
    let rb_hi = model.read32(0, GPU_BAR1_HI);
    if rb_hi != (base >> 32) as u32 || rb_lo & 0xffff_fff0 != (base as u32) & 0xffff_fff0 {
        return abort_chain(model, &saved_gpu, &saved_bridges, &changed, touched);
    }

    // 5. GPU decode restore.
    model.write16(0, GPU_CMD, u32::from(saved_gpu.cmd));
    if model.read16(0, GPU_CMD) & 0x0007 != saved_gpu.cmd & 0x0007 {
        return abort_chain(model, &saved_gpu, &saved_bridges, &changed, touched);
    }
    Ok(())
}

fn execute_chain(
    model: &mut FakeChain,
    placement: &ChainPlacement,
    select: u8,
    adv: u8,
) -> Result<Journal, ()> {
    execute_arm_txn(
        model,
        placement,
        select,
        adv,
        ArmOptions {
            pair_mask_reject: false,
            witness_fail: false,
        },
    )
}

/// Post-dance failure injection mirroring the loader's transactional arm:
/// the pair callback runs inside the saved placement transaction scope and
/// any failure (witness or pair) rolls the SAME saved config transaction
/// back with verified readback.
#[derive(Clone, Copy)]
struct ArmOptions {
    /// Pair rejection after the advertisement write / before the control
    /// write (supported-mask refusal shape): the pair restores its own
    /// advertisement and returns Err; Stage B must then roll back the
    /// committed placement.
    pair_mask_reject: bool,
    /// Witness refusal after the dance: roll back the committed placement
    /// and skip the pair entirely.
    witness_fail: bool,
}

fn execute_arm_txn(
    model: &mut FakeChain,
    placement: &ChainPlacement,
    select: u8,
    adv: u8,
    opts: ArmOptions,
) -> Result<Journal, ()> {
    let before = model.journal.len();
    let initial = model.snapshot();
    let n = model.bridges.len();
    let old: Vec<Option<Window>> = match placement {
        ChainPlacement::InPlace => (0..n).map(|i| model.bridges[i].window()).collect(),
        ChainPlacement::Move { .. } => (0..n).map(|i| model.bridges[i].window()).collect(),
        ChainPlacement::Expand(plan) => plan.levels.iter().map(|l| l.old).collect(),
    };
    let new: Vec<Option<Window>> = match placement {
        ChainPlacement::InPlace | ChainPlacement::Move { .. } => old.clone(),
        ChainPlacement::Expand(plan) => plan.levels.iter().map(|l| Some(l.new)).collect(),
    };
    let changed: Vec<bool> = old
        .iter()
        .zip(new.iter())
        .map(|(o, nw)| nw.is_some() && o != nw)
        .collect();
    let touched = changed.iter().any(|b| *b);
    let mut placement_committed = false;

    match placement {
        ChainPlacement::InPlace => {}
        ChainPlacement::Move { base } => {
            dance_chain(model, &old, &old, *base, &[])?;
            placement_committed = true;
        }
        ChainPlacement::Expand(plan) => {
            dance_chain(model, &old, &new, plan.base, &plan.reloc)?;
            placement_committed = true;
        }
    }

    let rollback_placement = |model: &mut FakeChain| {
        if placement_committed {
            assert!(
                rollback_chain(model, &initial.gpu, &initial.bridges, &changed, touched),
                "post-dance rollback verification failed"
            );
        }
    };

    if opts.witness_fail {
        rollback_placement(model);
        return Err(());
    }

    // XVE pair after the dance, inside the saved transaction scope.
    if adv != 0 {
        model.write32(0, XVE_ADVERTISE, 0x800 | (u32::from(adv) << 7));
    }
    if opts.pair_mask_reject {
        // Pair mask refusal after the advertisement landed: pair restores
        // its advertisement and returns Err; Stage B rolls back placement.
        rollback_placement(model);
        return Err(());
    }
    if select != 0 {
        model.write32(0, XVE_SELECT, u32::from(select) << 8);
    }
    Ok(model.journal[before..].to_vec())
}

#[test]
fn chain_move_uses_intersection_and_writes_no_bridge() {
    // W1 (outer) 8G, W0 (inner) 4G; target 1G with the start occupied ->
    // Move to 0x10_4000_0000 inside the intersection.
    let w1 = w(0x10_0000_0000, g(8));
    let w0 = w(0x10_0000_0000, g(4));
    let used = [w(0x10_0000_0000, g(1))];
    let placement = plan_placement_chain(
        Some(w(0x10_0000_0000, 256 << 20)),
        g(1),
        &[Some(w0), Some(w1)],
        &used,
        Some(w1),
        &[],
        &[],
    )
    .unwrap();
    assert_eq!(placement, ChainPlacement::Move { base: 0x10_4000_0000 });

    let mut model = FakeChain::new(0x10_0000_0000, &[&[0x10_0000_0000, g(4)], &[0x10_0000_0000, g(8)]], None);
    let journal = execute_chain(&mut model, &placement, 10, 9).unwrap();
    // No bridge writes (no cfg write to target 1 or 2).
    assert!(
        journal.iter().all(|&(t, _, _)| t == 0),
        "Move must not touch bridge registers: {journal:?}"
    );
    assert!(!journal.iter().any(|&(_, o, _)| o == BRIDGE_PF_LO));
    assert_eq!(model.gpu.bar1_hi, 0x10);
    assert_eq!(model.gpu.bar1_lo & 0xffff_fff0, 0x4000_0000);
    assert!(model.contained());
}

#[test]
fn chain_expands_only_innermost_when_outer_already_contains_it() {
    let ceiling = w(0x10_0000_0000, g(16));
    let w1 = w(0x10_0000_0000, g(8));
    let w0 = w(0x10_0000_0000, g(4));
    let placement = plan_placement_chain(
        Some(w(0x10_0000_0000, 256 << 20)),
        g(8),
        &[Some(w0), Some(w1)],
        &[],
        Some(ceiling),
        &[],
        &[],
    )
    .unwrap();
    let plan = match &placement {
        ChainPlacement::Expand(p) => p,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(plan.base, 0x10_0000_0000);
    assert_eq!(plan.levels[0].new, w1);
    assert_eq!(plan.levels[1].new, w1); // outer unchanged

    let mut model = FakeChain::new(0x10_0000_0000, &[&[0x10_0000_0000, g(4)], &[0x10_0000_0000, g(8)]], None);
    let journal = execute_chain(&mut model, &placement, 13, 7).unwrap();
    // Only the inner bridge (target 1) was rewritten; outer (target 2) untouched.
    assert!(journal.iter().any(|&(t, o, _)| t == 1 && o == BRIDGE_PF_LO));
    assert!(
        journal.iter().all(|&(t, _, _)| t != 2),
        "outer bridge must not be touched: {journal:?}"
    );
    assert_eq!(model.bridges[0].window(), Some(w1));
    assert_eq!(model.bridges[1].window(), Some(w1));
    assert!(model.contained());
}

#[test]
fn chain_outer_expand_preserves_peer_and_writes_outer_then_inner() {
    let ceiling = w(0x10_0000_0000, g(16));
    let w0 = w(0x10_0000_0000, g(4));
    let w1 = w(0x10_0000_0000, g(8));
    let peer = w(0x11_0000_0000, g(4));
    let placement = plan_placement_chain(
        Some(w(0x10_0000_0000, 256 << 20)),
        g(8),
        &[Some(w0), Some(w1)],
        &[peer],
        Some(ceiling),
        &[peer],
        &[],
    )
    .unwrap();
    let plan: &ChainPlan = match &placement {
        ChainPlacement::Expand(p) => p,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(plan.base, 0x12_0000_0000);
    assert_eq!(plan.levels[1].new, Window::new(0x11_0000_0000, 0x13_ffff_ffff).unwrap());
    assert!(plan.levels[1].new.contains_window(&peer));
    assert!(plan.levels[1].new.contains_window(&plan.levels[0].new));

    let mut model = FakeChain::new(0x10_0000_0000, &[&[0x10_0000_0000, g(4)], &[0x10_0000_0000, g(8)]], None);
    let journal = execute_chain(&mut model, &placement, 13, 7).unwrap();

    // Outer window write (target 2) precedes inner window write (target 1).
    let outer_lo = journal
        .iter()
        .position(|&(t, o, _)| t == 2 && o == BRIDGE_PF_LO)
        .expect("outer window write");
    let inner_lo = journal
        .iter()
        .position(|&(t, o, _)| t == 1 && o == BRIDGE_PF_LO)
        .expect("inner window write");
    assert!(outer_lo < inner_lo, "write windows outermost first");

    // For each changed bridge, the disable-first limit-upper clear (0x2c=0)
    // precedes its low-dword write.
    for target in [1usize, 2] {
        let disable = journal
            .iter()
            .position(|&(t, o, v)| t == target && o == BRIDGE_PF_LIMIT_HI && v == 0)
            .unwrap_or_else(|| panic!("missing disable-first write target {target}"));
        let low = journal
            .iter()
            .position(|&(t, o, _)| t == target && o == BRIDGE_PF_LO)
            .unwrap();
        assert!(disable < low, "target {target}: 0x2c=0 must precede 0x24");
    }

    assert_eq!(model.bridges[0].window(), Some(plan.levels[0].new));
    assert_eq!(model.bridges[1].window(), Some(plan.levels[1].new));
    assert!(model.bridges[1].window().unwrap().contains_window(&peer));
    assert!(model.contained());
}

#[test]
fn chain_expands_and_relocates_inner_sibling_bars() {
    let ceiling = w(0x10_0000_0000, g(32));
    let w0 = w(0x10_0000_0000, g(4));
    let w1 = w(0x10_0000_0000, g(8));
    let peer = w(0x11_0000_0000, g(4));
    let bar3 = w(0x10_1000_0000, 1 << 20);
    let used = [peer, bar3];
    let avoid = [peer];
    let relocatable = [bar3];
    let placement = plan_placement_chain(
        Some(w(0x10_0000_0000, 256 << 20)),
        g(8),
        &[Some(w0), Some(w1)],
        &used,
        Some(ceiling),
        &avoid,
        &relocatable,
    )
    .unwrap();
    let plan = match &placement {
        ChainPlacement::Expand(p) => p,
        other => panic!("unexpected {other:?}"),
    };
    assert_eq!(plan.base, 0x12_0000_0000);
    assert_eq!(plan.reloc, vec![(bar3, 0x14_0000_0000)]);
    assert_eq!(
        plan.levels[0].new,
        Window::new(0x12_0000_0000, 0x14_000f_ffff).unwrap()
    );
    assert_eq!(plan.levels[1].new.start, 0x11_0000_0000);
    assert_eq!(plan.levels[1].new.end, 0x14_000f_ffff);

    let mut model = FakeChain::new(
        0x10_0000_0000,
        &[&[0x10_0000_0000, g(4)], &[0x10_0000_0000, g(8)]],
        Some((0x10_1000_0000, 1 << 20)),
    );
    let journal = execute_chain(&mut model, &placement, 13, 7).unwrap();
    // Siblings move before BAR1, and BAR1 move is high-then-low.
    let bar3_hi = journal
        .iter()
        .position(|&(t, o, _)| t == 0 && o == GPU_BAR3_HI)
        .expect("BAR3 relocation");
    let bar1_hi = journal
        .iter()
        .position(|&(t, o, _)| t == 0 && o == GPU_BAR1_HI)
        .expect("BAR1 move");
    assert!(bar3_hi < bar1_hi, "sibling BAR moves before BAR1");
    assert_eq!(model.bar3_window(), Some(w(0x14_0000_0000, 1 << 20)));
    assert_eq!(model.bridges[0].window(), Some(plan.levels[0].new));
    assert_eq!(model.bridges[1].window(), Some(plan.levels[1].new));
    assert!(model.contained());
}

#[test]
fn chain_refuses_non_nested_or_disabled_windows() {
    let lo = w(0x10_0000_0000, g(4));
    let hi = w(0x20_0000_0000, g(4));
    assert!(plan_placement_chain(
        Some(w(0x10_0000_0000, 256 << 20)),
        g(1),
        &[Some(lo), Some(hi)],
        &[],
        Some(hi),
        &[],
        &[],
    )
    .is_none());
    assert!(plan_placement_chain(
        Some(w(0x10_0000_0000, 256 << 20)),
        g(1),
        &[Some(lo), None],
        &[],
        Some(lo),
        &[],
        &[],
    )
    .is_none());
}

#[test]
fn chain_rollback_restores_all_levels_on_window_write_failure() {
    let ceiling = w(0x10_0000_0000, g(16));
    let w0 = w(0x10_0000_0000, g(4));
    let w1 = w(0x10_0000_0000, g(8));
    let peer = w(0x11_0000_0000, g(4));
    let placement = plan_placement_chain(
        Some(w(0x10_0000_0000, 256 << 20)),
        g(8),
        &[Some(w0), Some(w1)],
        &[peer],
        Some(ceiling),
        &[peer],
        &[],
    )
    .unwrap();
    let mut model = FakeChain::new(0x10_0000_0000, &[&[0x10_0000_0000, g(4)], &[0x10_0000_0000, g(8)]], None);
    let initial = model.snapshot();
    // Drop the inner window's base-upper write: its readback fails
    // after the outer window was already written and the inner
    // limit-upper clear landed. Rollback must restore both levels and
    // commands. (0x24 alone would keep the same value here because the
    // 1MiB-granular low dwords of old/new are both 0x0000/0xfff0.)
    model.fail_once = Some((1, BRIDGE_PF_BASE_HI));
    let before = model.journal.len();
    assert!(execute_chain(&mut model, &placement, 13, 7).is_err());
    assert_eq!(model.snapshot(), initial, "rollback must restore every register");
    // A rollback ran (writes after the failure restored the saved state).
    assert!(model.journal.len() > before);
    assert!(!model.journal.iter().any(|&(_, o, _)| o == XVE_SELECT));
}

#[test]
fn chain_rollback_restores_windows_and_siblings_on_sibling_write_failure() {
    let ceiling = w(0x10_0000_0000, g(32));
    let w0 = w(0x10_0000_0000, g(4));
    let w1 = w(0x10_0000_0000, g(8));
    let peer = w(0x11_0000_0000, g(4));
    let bar3 = w(0x10_1000_0000, 1 << 20);
    let used = [peer, bar3];
    let avoid = [peer];
    let relocatable = [bar3];
    let placement = plan_placement_chain(
        Some(w(0x10_0000_0000, 256 << 20)),
        g(8),
        &[Some(w0), Some(w1)],
        &used,
        Some(ceiling),
        &avoid,
        &relocatable,
    )
    .unwrap();
    let mut model = FakeChain::new(
        0x10_0000_0000,
        &[&[0x10_0000_0000, g(4)], &[0x10_0000_0000, g(8)]],
        Some((0x10_1000_0000, 1 << 20)),
    );
    let initial = model.snapshot();
    // Drop the BAR3 low-dword write after both bridge windows were
    // rewritten: rollback must restore both windows, commands and BAR1.
    model.fail_once = Some((0, GPU_BAR3_LO));
    assert!(execute_chain(&mut model, &placement, 13, 7).is_err());
    assert_eq!(model.snapshot(), initial);
}

#[test]
fn chain_rolls_back_placement_when_pair_refused_after_dance() {
    // Expand transaction committed, then the pair callback rejects on the
    // supported-mask guard (advertisement write landed, control write
    // never ran). The SAME saved placement transaction must be rolled
    // back and verified: every bridge/GPU register returns to the
    // pre-dance snapshot and no select write lands.
    let ceiling = w(0x10_0000_0000, g(16));
    let w0 = w(0x10_0000_0000, g(4));
    let w1 = w(0x10_0000_0000, g(8));
    let peer = w(0x11_0000_0000, g(4));
    let placement = plan_placement_chain(
        Some(w(0x10_0000_0000, 256 << 20)),
        g(8),
        &[Some(w0), Some(w1)],
        &[peer],
        Some(ceiling),
        &[peer],
        &[],
    )
    .unwrap();
    let mut model = FakeChain::new(
        0x10_0000_0000,
        &[&[0x10_0000_0000, g(4)], &[0x10_0000_0000, g(8)]],
        None,
    );
    let initial = model.snapshot();
    let before = model.journal.len();
    let got = execute_arm_txn(
        &mut model,
        &placement,
        13,
        7,
        ArmOptions {
            pair_mask_reject: true,
            witness_fail: false,
        },
    );
    assert!(got.is_err());
    assert_eq!(model.snapshot(), initial, "post-pair placement rollback restored every register");
    let journal = &model.journal[before..];
    assert!(journal.iter().any(|&(t, o, _)| t == 1 && o == BRIDGE_PF_LO));
    assert!(journal.iter().any(|&(_, o, _)| o == XVE_ADVERTISE));
    assert!(
        journal.iter().all(|&(_, o, _)| o != XVE_SELECT),
        "pair refusal must not reach the control write"
    );
    // The rollback writes land after the advertisement write.
    let i_adv = journal
        .iter()
        .position(|&(_, o, _)| o == XVE_ADVERTISE)
        .unwrap();
    let i_rb_window = journal
        .iter()
        .enumerate()
        .filter(|(_, &(_, o, _))| o == BRIDGE_PF_LO)
        .map(|(i, _)| i)
        .max()
        .unwrap();
    assert!(i_rb_window > i_adv, "rollback restores windows after pair refusal");
}

#[test]
fn chain_rolls_back_placement_when_witness_fails_after_dance() {
    // Witness refusal after the committed dance rolls the same saved
    // transaction back and never invokes the pair (no XVE writes at all).
    let ceiling = w(0x10_0000_0000, g(16));
    let w0 = w(0x10_0000_0000, g(4));
    let w1 = w(0x10_0000_0000, g(8));
    let peer = w(0x11_0000_0000, g(4));
    let placement = plan_placement_chain(
        Some(w(0x10_0000_0000, 256 << 20)),
        g(8),
        &[Some(w0), Some(w1)],
        &[peer],
        Some(ceiling),
        &[peer],
        &[],
    )
    .unwrap();
    let mut model = FakeChain::new(
        0x10_0000_0000,
        &[&[0x10_0000_0000, g(4)], &[0x10_0000_0000, g(8)]],
        None,
    );
    let initial = model.snapshot();
    let before = model.journal.len();
    let got = execute_arm_txn(
        &mut model,
        &placement,
        13,
        7,
        ArmOptions {
            pair_mask_reject: false,
            witness_fail: true,
        },
    );
    assert!(got.is_err());
    assert_eq!(model.snapshot(), initial);
    let journal = &model.journal[before..];
    assert!(journal.iter().all(|&(_, o, _)| o != XVE_ADVERTISE && o != XVE_SELECT));
    assert!(journal.iter().any(|&(_, o, _)| o == BRIDGE_PF_LO));
}

#[test]
fn chain_move_rolls_back_bar1_when_pair_fails_after_dance() {
    // Move tier (no bridge writes): a post-dance pair failure restores
    // BAR1/command from the saved transaction with verified readback.
    let w1 = w(0x10_0000_0000, g(8));
    let w0 = w(0x10_0000_0000, g(4));
    let used = [w(0x10_0000_0000, g(1))];
    let placement = plan_placement_chain(
        Some(w(0x10_0000_0000, 256 << 20)),
        g(1),
        &[Some(w0), Some(w1)],
        &used,
        Some(w1),
        &[],
        &[],
    )
    .unwrap();
    assert!(matches!(placement, ChainPlacement::Move { .. }));
    let mut model = FakeChain::new(
        0x10_0000_0000,
        &[&[0x10_0000_0000, g(4)], &[0x10_0000_0000, g(8)]],
        None,
    );
    let initial = model.snapshot();
    let got = execute_arm_txn(
        &mut model,
        &placement,
        10,
        4,
        ArmOptions {
            pair_mask_reject: true,
            witness_fail: false,
        },
    );
    assert!(got.is_err());
    assert_eq!(model.snapshot(), initial);
}
