//! Stage B new-BAR1-address VRAM marker witness scenarios
//! (`docs/evidence/rebar-place-96g-hang-1216/`).
//!
//! The 96 GiB pin hang proved config-space readbacks can be green while the
//! host root complex does not decode the new BAR1 base at all: `witness()`
//! only read BAR0 (untouched) and the first real BAR1/framebuffer access
//! happened later when Windows/console rebound. The witness therefore
//! saves BAR1[0] at the NEW base, writes a marker, reads it back, restores
//! the original word and verifies the restore.
//!
//! These scenarios mirror the loader arm's transaction shape:
//!   plan -> dance -> witness (BAR0 liveness + containment + VRAM marker)
//!        -> XVE pair (only when the witness passes)
//! Any witness failure rolls the same saved placement transaction back
//! (every config register readback-verified) and skips the pair.
//!
//! Memory model:
//! - the loader reaches the new BAR1 base through CPU identity-mapped
//!   volatile MMIO after a 4-level page-table walk (`reswin::witness`);
//! - `pt_mapped` models that page-table gate;
//! - `host_decode` = the host MMIO pool the CPU/root complex actually
//!   forwards (Z170-A field truth: [128 GiB, 192 GiB));
//! - BAR1 decodes a host access only when the GPU command has MEM decode
//!   on, the address is inside the current BAR1 aperture, AND it is inside
//!   `host_decode`. Outside decode, writes are silently dropped and reads
//!   return 0xffff_ffff (the PCIe UR shape);
//! - fault injections cover stale/cached readback (writes ignored, old
//!   value returned) and a failed restore (marker left behind).

use reswin::map::Window;
use reswin::plan::{plan_placement, Placement};
use reswin::witness::{judge, marker_for, Verdict};

const GPU_CMD: u32 = 0x04;
const GPU_BAR1_LO: u32 = 0x14;
const GPU_BAR1_HI: u32 = 0x18;
const BRIDGE_CMD: u32 = 0x04;
const BRIDGE_PF_LO: u32 = 0x24;
const BRIDGE_PF_BASE_HI: u32 = 0x28;
const BRIDGE_PF_LIMIT_HI: u32 = 0x2c;
const XVE_ADVERTISE: u32 = 0x0008_8610;
const XVE_SELECT: u32 = 0x0008_8bc0;

fn w(start: u64, len: u64) -> Window {
    Window::from_start_len(start, len).unwrap()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GpuCfg {
    cmd: u16,
    bar1_lo: u32,
    bar1_hi: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct BridgeCfg {
    cmd: u16,
    pf_lo: u32,
    pf_base_hi: u32,
    pf_limit_hi: u32,
}

impl BridgeCfg {
    fn from_window(win: Window) -> Self {
        let (base_lo, limit_lo, base_hi, limit_hi) =
            reswin::bridge::encode_prefetch_window(win).unwrap();
        Self {
            cmd: 0x0007,
            pf_lo: (u32::from(limit_lo) << 16) | u32::from(base_lo),
            pf_base_hi: base_hi,
            pf_limit_hi: limit_hi,
        }
    }

    fn window(&self) -> Option<Window> {
        reswin::bridge::prefetch_window(
            (self.pf_lo & 0xffff) as u16,
            (self.pf_lo >> 16) as u16,
            self.pf_base_hi,
            self.pf_limit_hi,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Snapshot {
    gpu: GpuCfg,
    bridge: BridgeCfg,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WitnessFault {
    None,
    /// Stale/cached readback shape: every read returns `v`, every write
    /// is ignored (a stale mapping/cache is being hit instead of the new
    /// decode).
    StaleCached(u32),
    /// Marker store succeeds, the restore store is ignored (marker left
    /// in VRAM) - must fail closed and log loudly.
    RestoreIgnored,
    /// Checked read at the new base returns an error (None) - no write.
    ReadFails,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    Placed { base: u64 },
    RolledBack,
    Refused,
}

struct ArmResult {
    outcome: Outcome,
    witness_passed: bool,
    pair_invoked: bool,
    verdict: Option<Verdict>,
}

struct FakeCard {
    gpu: GpuCfg,
    bridge: BridgeCfg,
    size_idx: u8,
    adv_field: u8,
    /// Framebuffer word at BAR1 offset 0 (offset 0 maps the same VRAM
    /// word through any BAR1 base, like real hardware).
    vram0: u32,
    /// Host-decoded MMIO pool (root complex actually forwards here).
    host_decode: Window,
    /// Loader page-table gate: false = the 4-level identity walk rejects
    /// the new base, so the marker access must never happen.
    pt_mapped: bool,
    fault: WitnessFault,
    gpu_writes: Vec<(u32, u32)>,
    bridge_writes: Vec<(u32, u32)>,
    bar1_mem_reads: usize,
    bar1_mem_writes: Vec<(u64, u32)>,
    marker_write_seen: bool,
    pair_invoked: bool,
    last_verdict: Option<Verdict>,
}

impl FakeCard {
    fn new(bar1_base: u64, pf: Window, host_decode: Window, vram0: u32) -> Self {
        Self {
            gpu: GpuCfg {
                cmd: 0x0007,
                bar1_lo: (bar1_base as u32) | 0xc,
                bar1_hi: (bar1_base >> 32) as u32,
            },
            bridge: BridgeCfg::from_window(pf),
            size_idx: 8, // factory 256 MiB select
            adv_field: 2,
            vram0,
            host_decode,
            pt_mapped: true,
            fault: WitnessFault::None,
            gpu_writes: Vec::new(),
            bridge_writes: Vec::new(),
            bar1_mem_reads: 0,
            bar1_mem_writes: Vec::new(),
            marker_write_seen: false,
            pair_invoked: false,
            last_verdict: None,
        }
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            gpu: self.gpu,
            bridge: self.bridge,
        }
    }

    fn bar1_base(&self) -> u64 {
        (u64::from(self.gpu.bar1_hi) << 32) | u64::from(self.gpu.bar1_lo & 0xffff_fff0)
    }

    fn bar1_aperture(&self) -> Window {
        let size = 1u64 << (20 + self.size_idx);
        w(self.bar1_base(), size)
    }

    fn window(&self) -> Window {
        self.bridge.window().unwrap()
    }

    fn select_aperture(&self) -> u64 {
        1u64 << (20 + self.size_idx)
    }

    /// Containment witness (the existing check): demand aperture aligned
    /// at BAR1's base and inside the parent window, selected decode
    /// contained.
    fn contained(&self, base: u64, demand: u64) -> bool {
        let demand_ok = base & (demand - 1) == 0
            && Window::from_start_len(base, demand)
                .is_some_and(|d| self.window().contains_window(&d));
        let select_ok = self.window().contains_window(&w(base, self.select_aperture()));
        demand_ok && select_ok
    }

    // ---- config-space accesses -------------------------------------

    fn write16(&mut self, off: u32, v: u32) {
        self.gpu_writes.push((off, v));
        match off {
            GPU_CMD => self.gpu.cmd = v as u16,
            _ => panic!("unexpected gpu write16 {off:#x}"),
        }
    }

    fn write32(&mut self, off: u32, v: u32) {
        self.gpu_writes.push((off, v));
        match off {
            GPU_BAR1_LO => {
                self.gpu.bar1_lo = (v & 0xffff_fff0) | (self.gpu.bar1_lo & 0xf);
            }
            GPU_BAR1_HI => self.gpu.bar1_hi = v,
            XVE_ADVERTISE => self.adv_field = ((v >> 7) & 0xf) as u8,
            XVE_SELECT => self.size_idx = ((v >> 8) & 0x1f) as u8,
            BRIDGE_PF_LO => {
                self.bridge_writes.push((off, v));
                self.bridge.pf_lo = v;
            }
            BRIDGE_PF_BASE_HI => {
                self.bridge_writes.push((off, v));
                self.bridge.pf_base_hi = v;
            }
            BRIDGE_PF_LIMIT_HI => {
                self.bridge_writes.push((off, v));
                self.bridge.pf_limit_hi = v;
            }
            _ => panic!("unexpected gpu write32 {off:#x}"),
        }
    }

    fn read16(&self, off: u32) -> u16 {
        match off {
            GPU_CMD => self.gpu.cmd,
            _ => panic!("unexpected read16 {off:#x}"),
        }
    }

    fn read32(&self, off: u32) -> u32 {
        match off {
            GPU_BAR1_LO => self.gpu.bar1_lo,
            GPU_BAR1_HI => self.gpu.bar1_hi,
            BRIDGE_PF_LO => self.bridge.pf_lo,
            BRIDGE_PF_BASE_HI => self.bridge.pf_base_hi,
            BRIDGE_PF_LIMIT_HI => self.bridge.pf_limit_hi,
            _ => panic!("unexpected read32 {off:#x}"),
        }
    }

    fn write_bridge_cmd(&mut self, v: u32) {
        self.bridge_writes.push((BRIDGE_CMD, v));
        self.bridge.cmd = v as u16;
    }

    // ---- BAR1 memory model (CPU identity-mapped MMIO) --------------

    fn decodes(&self, addr: u64) -> bool {
        self.gpu.cmd & 0x0002 != 0
            && self.bar1_aperture().contains(addr)
            && self.host_decode.contains(addr)
    }

    fn bar1_read(&mut self, addr: u64) -> Option<u32> {
        self.bar1_mem_reads += 1;
        if self.fault == WitnessFault::ReadFails {
            return None;
        }
        if let WitnessFault::StaleCached(v) = self.fault {
            return Some(v);
        }
        if self.decodes(addr) {
            Some(self.vram0)
        } else {
            // PCIe UR / no-decode read shape.
            Some(0xffff_ffff)
        }
    }

    /// Returns true when the access was accepted (SUCCESS status). A
    /// write to a non-decoded address is a posted write to nowhere: the
    /// API still returns SUCCESS, the value simply never lands.
    fn bar1_write(&mut self, addr: u64, v: u32) -> bool {
        self.bar1_mem_writes.push((addr, v));
        match self.fault {
            WitnessFault::StaleCached(_) => true, // ignored
            WitnessFault::RestoreIgnored => {
                if self.marker_write_seen {
                    // Second write (the restore) is dropped.
                    true
                } else {
                    self.marker_write_seen = true;
                    if self.decodes(addr) {
                        self.vram0 = v;
                    }
                    true
                }
            }
            WitnessFault::None | WitnessFault::ReadFails => {
                if self.decodes(addr) {
                    self.vram0 = v;
                }
                true
            }
        }
    }

    // ---- transaction pieces ----------------------------------------

    fn rollback(&mut self, saved: &Snapshot, bridges_touched: bool) -> bool {
        let mut ok = true;
        if bridges_touched {
            // Quiesce bridge MSE, restore window (disable-first order),
            // restore bridge command.
            self.write_bridge_cmd(u32::from(saved.bridge.cmd & !0x0002));
            self.write32(BRIDGE_PF_LIMIT_HI, 0);
            self.write32(BRIDGE_PF_LO, saved.bridge.pf_lo);
            self.write32(BRIDGE_PF_BASE_HI, saved.bridge.pf_base_hi);
            self.write32(BRIDGE_PF_LIMIT_HI, saved.bridge.pf_limit_hi);
            if self.bridge.window() != saved.bridge.window() {
                ok = false;
            }
            self.write_bridge_cmd(u32::from(saved.bridge.cmd));
            if self.bridge.cmd & 0x0002 != saved.bridge.cmd & 0x0002 {
                ok = false;
            }
        }
        self.write32(GPU_BAR1_HI, saved.gpu.bar1_hi);
        self.write32(GPU_BAR1_LO, saved.gpu.bar1_lo);
        if self.read32(GPU_BAR1_LO) != saved.gpu.bar1_lo
            || self.read32(GPU_BAR1_HI) != saved.gpu.bar1_hi
        {
            ok = false;
        }
        self.write16(GPU_CMD, u32::from(saved.gpu.cmd));
        if self.read16(GPU_CMD) & 0x0007 != saved.gpu.cmd & 0x0007 {
            ok = false;
        }
        ok
    }

    fn dance(
        &mut self,
        saved: &Snapshot,
        base: u64,
        new_pf: Option<Window>,
    ) -> bool {
        // 1. GPU decode off.
        self.write16(GPU_CMD, u32::from(saved.gpu.cmd & !0x0006));
        if self.read16(GPU_CMD) & 0x0006 != 0 {
            return false;
        }
        // 2. Expand tier: bridge MSE off, window disable-first, MSE on.
        if let Some(win) = new_pf {
            self.write_bridge_cmd(u32::from(saved.bridge.cmd & !0x0002));
            if self.bridge.cmd & 0x0002 != 0 {
                return false;
            }
            let Some((base_lo, limit_lo, base_hi, limit_hi)) =
                reswin::bridge::encode_prefetch_window(win)
            else {
                return false;
            };
            self.write32(BRIDGE_PF_LIMIT_HI, 0);
            self.write32(BRIDGE_PF_LO, (u32::from(limit_lo) << 16) | u32::from(base_lo));
            self.write32(BRIDGE_PF_BASE_HI, base_hi);
            self.write32(BRIDGE_PF_LIMIT_HI, limit_hi);
            if self.bridge.window() != Some(win) {
                return false;
            }
            self.write_bridge_cmd(u32::from(saved.bridge.cmd));
            if self.bridge.cmd & 0x0002 != saved.bridge.cmd & 0x0002 {
                return false;
            }
        }
        // 3. BAR1 move: high dword first, low dword keeps flags.
        let flags = saved.gpu.bar1_lo & 0xf;
        self.write32(GPU_BAR1_HI, (base >> 32) as u32);
        self.write32(GPU_BAR1_LO, (base as u32) | flags);
        if self.read32(GPU_BAR1_HI) != (base >> 32) as u32
            || self.read32(GPU_BAR1_LO) & 0xffff_fff0 != (base as u32) & 0xffff_fff0
        {
            return false;
        }
        // 4. GPU decode restore (same position as loader step 6).
        self.write16(GPU_CMD, u32::from(saved.gpu.cmd));
        if self.read16(GPU_CMD) & 0x0007 != saved.gpu.cmd & 0x0007 {
            return false;
        }
        true
    }

    /// Mirror of loader witness(): existing BAR0/containment checks plus
    /// the VMEM marker protocol through the new BAR1 base. Uses the
    /// shipped `reswin::witness` verdict logic.
    fn witness(&mut self, base: u64, demand: u64) -> bool {
        if !self.contained(base, demand) {
            return false;
        }
        // MEM decode must be on and live BAR1 base must equal planned base.
        if self.gpu.cmd & 0x0002 == 0 || self.bar1_base() != base {
            return false;
        }
        // Page-table gate: never touch the address if not mapped writable.
        if !self.pt_mapped {
            return false;
        }
        let Some(saved) = self.bar1_read(base) else {
            return false;
        };
        let marker = marker_for(saved);
        let write_ok = self.bar1_write(base, marker);
        let marker_readback = if write_ok { self.bar1_read(base) } else { None };
        // Restore is always attempted after the marker store attempt.
        let _restore_ok = self.bar1_write(base, saved);
        let restored = self.bar1_read(base);
        let verdict = judge(Some(saved), marker, marker_readback, restored);
        self.last_verdict = Some(verdict);
        verdict.passed()
    }
}

fn run_arm(
    card: &mut FakeCard,
    used: &[Window],
    ceiling: Option<Window>,
    select: u8,
    adv: u8,
) -> ArmResult {
    let select_size = 1u64 << (20 + select);
    let demand = if adv > 0 {
        select_size.max(1u64 << (20 + u32::from(adv) + 6))
    } else {
        select_size
    };
    let bar1 = w(card.bar1_base(), 256 << 20);
    let placement = plan_placement(
        Some(bar1),
        demand,
        Some(card.window()),
        used,
        ceiling,
        &[],
    );
    let Some(placement) = placement else {
        return ArmResult {
            outcome: Outcome::Refused,
            witness_passed: false,
            pair_invoked: false,
            verdict: None,
        };
    };
    match placement {
        Placement::InPlace => {
            // InPlace runs the pair directly (loader witness is post-dance
            // only); not exercised by these scenarios.
            card.pair_invoked = true;
            ArmResult {
                outcome: Outcome::Placed {
                    base: card.bar1_base(),
                },
                witness_passed: true,
                pair_invoked: true,
                verdict: None,
            }
        }
        Placement::Move { base } => {
            let saved = card.snapshot();
            if !card.dance(&saved, base, None) {
                assert!(card.rollback(&saved, false), "dance rollback verification");
                return ArmResult {
                    outcome: Outcome::RolledBack,
                    witness_passed: false,
                    pair_invoked: false,
                    verdict: None,
                };
            }
            if !card.witness(base, demand) {
                assert!(card.rollback(&saved, false), "witness rollback verification");
                return ArmResult {
                    outcome: Outcome::RolledBack,
                    witness_passed: false,
                    pair_invoked: false,
                    verdict: card.last_verdict,
                };
            }
            card.pair_invoked = true;
            if adv != 0 {
                card.write32(XVE_ADVERTISE, 0x800 | (u32::from(adv) << 7));
            }
            if select != 0 {
                card.write32(XVE_SELECT, u32::from(select) << 8);
            }
            ArmResult {
                outcome: Outcome::Placed { base },
                witness_passed: true,
                pair_invoked: true,
                verdict: card.last_verdict,
            }
        }
        Placement::Expand(plan) => {
            let saved = card.snapshot();
            let new_pf = plan.window;
            if !card.dance(&saved, plan.base, Some(new_pf)) {
                assert!(card.rollback(&saved, true), "dance rollback verification");
                return ArmResult {
                    outcome: Outcome::RolledBack,
                    witness_passed: false,
                    pair_invoked: false,
                    verdict: None,
                };
            }
            if !card.witness(plan.base, demand) {
                assert!(card.rollback(&saved, true), "witness rollback verification");
                return ArmResult {
                    outcome: Outcome::RolledBack,
                    witness_passed: false,
                    pair_invoked: false,
                    verdict: card.last_verdict,
                };
            }
            card.pair_invoked = true;
            if adv != 0 {
                card.write32(XVE_ADVERTISE, 0x800 | (u32::from(adv) << 7));
            }
            if select != 0 {
                card.write32(XVE_SELECT, u32::from(select) << 8);
            }
            ArmResult {
                outcome: Outcome::Placed { base: plan.base },
                witness_passed: true,
                pair_invoked: true,
                verdict: card.last_verdict,
            }
        }
    }
}

/// Z170-A field geometry: BAR1 256M at 0xc0000000, parent PF window
/// [0xc0000000, 0xd20fffff]; BAR0 below 4G outside the window; host high
/// MMIO decode pool [0x2000000000, 0x3000000000) (128 GiB..192 GiB).
fn z170a_card(host_decode: Window) -> FakeCard {
    FakeCard::new(
        0xc000_0000,
        w(0xc000_0000, 0x1210_0000),
        host_decode,
        0x1234_5678,
    )
}

fn z170a_used() -> Vec<Window> {
    vec![w(0xde00_0000, 16 << 20)]
}

#[test]
fn live_decode_on_new_base_passes_and_restores_marker() {
    // Good pin: 128GB/64GB -> BAR1 moves to 0x2000000000 inside the host
    // decode pool. Marker store and restore both verify; the pair runs and
    // the framebuffer word is back to its original value.
    let host_pool = w(0x20_0000_0000, 64 << 30);
    let mut card = z170a_card(host_pool);
    let initial_vram = card.vram0;
    let result = run_arm(&mut card, &z170a_used(), Some(host_pool), 11, 9);

    assert_eq!(result.outcome, Outcome::Placed { base: 0x20_0000_0000 });
    assert!(result.witness_passed);
    assert_eq!(result.verdict, Some(Verdict::Pass));
    assert!(result.pair_invoked, "pair runs only after the witness passes");
    assert_eq!(card.bar1_base(), 0x20_0000_0000);
    assert_eq!(card.size_idx, 11);
    assert_eq!(card.adv_field, 9);

    // (d) marker restored on pass: VRAM word equals the saved original,
    // and the memory journal shows marker then original at the new base.
    assert_eq!(card.vram0, initial_vram);
    let marker = marker_for(initial_vram);
    assert_ne!(marker, initial_vram);
    assert_eq!(
        card.bar1_mem_writes,
        vec![
            (0x20_0000_0000, marker),
            (0x20_0000_0000, initial_vram),
        ],
        "marker written then restored at the NEW BAR1 base"
    );
    // The XVE pair landed after the witness.
    assert!(card.gpu_writes.contains(&(XVE_ADVERTISE, 0x800 | (9 << 7))));
    assert!(card.gpu_writes.contains(&(XVE_SELECT, 11 << 8)));
}

#[test]
fn pin_96g_host_decode_dead_rolls_back_placement_and_skips_pair() {
    // The 96G/64G pin: planner places 32G at 0x1800000000 (96-128 GiB),
    // BELOW the host decode pool [0x2000000000, 0x3000000000). Config
    // readbacks stay green but the new BAR1 base does not decode: saved
    // reads 0xffffffff, marker write is dropped, marker readback is
    // 0xffffffff -> MarkerMismatch -> witness rejects, placement rolls
    // back, and the XVE pair is never invoked.
    let host_pool = w(0x20_0000_0000, 64 << 30);
    let bad_ceiling = w(0x18_0000_0000, 64 << 30);
    let mut card = z170a_card(host_pool);
    let initial = card.snapshot();
    let initial_vram = card.vram0;
    let result = run_arm(&mut card, &z170a_used(), Some(bad_ceiling), 11, 9);

    assert_eq!(result.outcome, Outcome::RolledBack);
    assert!(!result.witness_passed);
    assert!(!result.pair_invoked, "witness failure skips the XVE pair");
    assert!(matches!(
        result.verdict,
        Some(Verdict::MarkerMismatch {
            saved: 0xffff_ffff,
            readback: Some(0xffff_ffff),
            ..
        })
    ));
    // The committed dance did move BAR1 to the hole before the witness
    // rejected it; rollback restored every saved config register.
    assert!(card.gpu_writes.iter().any(|&(o, _)| o == GPU_BAR1_HI));
    assert_eq!(card.snapshot(), initial, "placement transaction rolled back");
    assert!(
        !card.gpu_writes.iter().any(|&(o, _)| o == XVE_ADVERTISE || o == XVE_SELECT),
        "no XVE pair writes on witness rejection"
    );
    // The host-decode-dead store never reached VRAM.
    assert_eq!(card.vram0, initial_vram);
}

#[test]
fn stale_cached_readback_rejects_and_rolls_back() {
    // New base is inside the host decode pool, but the access path is
    // stale/cached: writes are ignored and the old value comes back. The
    // marker readback never equals the marker -> reject, roll back the
    // placement, skip the pair.
    let host_pool = w(0x20_0000_0000, 64 << 30);
    let mut card = z170a_card(host_pool);
    let initial = card.snapshot();
    let stale = 0xfeed_face;
    card.fault = WitnessFault::StaleCached(stale);
    card.vram0 = 0x1234_5678;
    let result = run_arm(&mut card, &z170a_used(), Some(host_pool), 11, 9);

    assert_eq!(result.outcome, Outcome::RolledBack);
    assert!(!result.witness_passed);
    assert!(!result.pair_invoked);
    assert_eq!(
        result.verdict,
        Some(Verdict::MarkerMismatch {
            saved: stale,
            marker: marker_for(stale),
            readback: Some(stale),
        })
    );
    assert_eq!(card.snapshot(), initial);
    assert!(!card.gpu_writes.iter().any(|&(o, _)| o == XVE_SELECT));
    assert_eq!(card.vram0, 0x1234_5678, "stale path never stored the marker");
}

#[test]
fn restore_mismatch_rejects_and_rolls_back_placement() {
    // Marker lands and reads back, but the restore write is dropped: the
    // marker remains in VRAM. This is the loudest failure - still return
    // false so the caller rolls back the placement and skips the pair.
    let host_pool = w(0x20_0000_0000, 64 << 30);
    let mut card = z170a_card(host_pool);
    let initial = card.snapshot();
    let initial_vram = card.vram0;
    card.fault = WitnessFault::RestoreIgnored;
    let result = run_arm(&mut card, &z170a_used(), Some(host_pool), 11, 9);

    assert_eq!(result.outcome, Outcome::RolledBack);
    assert!(!result.witness_passed);
    assert!(!result.pair_invoked);
    let marker = marker_for(initial_vram);
    assert_eq!(
        result.verdict,
        Some(Verdict::RestoreMismatch {
            saved: initial_vram,
            marker,
            marker_readback: Some(marker),
            restored: Some(marker),
        })
    );
    // Marker store happened, restore did not: model shows the leftover.
    assert_eq!(card.vram0, marker);
    assert_eq!(card.snapshot(), initial, "placement config still rolled back");
    assert!(
        card.bar1_mem_writes.contains(&(0x20_0000_0000, marker)),
        "marker write was issued before the failed restore"
    );
    assert!(!card.gpu_writes.iter().any(|&(o, _)| o == XVE_ADVERTISE || o == XVE_SELECT));
}

#[test]
fn unmapped_page_table_rejects_without_touching_new_base() {
    // The 4-level identity-page-table gate rejects the new base: the
    // witness must fail without reading or writing the address at all
    // (no fault), then roll back placement and skip the pair.
    let host_pool = w(0x20_0000_0000, 64 << 30);
    let mut card = z170a_card(host_pool);
    let initial = card.snapshot();
    let initial_vram = card.vram0;
    card.pt_mapped = false;
    let result = run_arm(&mut card, &z170a_used(), Some(host_pool), 11, 9);

    assert_eq!(result.outcome, Outcome::RolledBack);
    assert!(!result.witness_passed);
    assert!(!result.pair_invoked);
    assert_eq!(card.bar1_mem_reads, 0, "gate failure must not probe BAR1");
    assert!(card.bar1_mem_writes.is_empty(), "gate failure writes nothing");
    assert_eq!(card.vram0, initial_vram);
    assert_eq!(card.snapshot(), initial);
}

#[test]
fn checked_read_failure_rejects_without_writing_marker() {
    // Initial checked read of BAR1[0] fails -> witness rejects with zero
    // marker writes; placement rolls back and the pair is skipped.
    let host_pool = w(0x20_0000_0000, 64 << 30);
    let mut card = z170a_card(host_pool);
    let initial = card.snapshot();
    let initial_vram = card.vram0;
    card.fault = WitnessFault::ReadFails;
    let result = run_arm(&mut card, &z170a_used(), Some(host_pool), 11, 9);

    assert_eq!(result.outcome, Outcome::RolledBack);
    assert!(!result.witness_passed);
    assert!(!result.pair_invoked);
    assert!(card.bar1_mem_writes.is_empty(), "failed pre-read writes nothing");
    assert_eq!(card.vram0, initial_vram);
    assert_eq!(card.snapshot(), initial);
}

#[test]
fn move_path_live_decode_passes_and_restores_marker() {
    // #335 Move geometry (no bridge writes): BAR1 moves to the tail hole
    // inside the existing parent window, the new base is host-decoded, so
    // the marker witness passes and the original word is restored.
    let pf = w(0x4050_0000_00, 0x100_0000_00);
    let mut card = FakeCard::new(0x4050_0000_00, pf, pf, 0x0bad_c0de);
    let initial_vram = card.vram0;
    let used = [
        w(0x4060_0000_00, 32 << 20),
        w(0x6f00_0000, 16 << 20),
    ];
    // select 11 (2 GiB) + advertise field 5 (top size_idx 11 = 2 GiB).
    let result = run_arm(&mut card, &used, None, 11, 5);

    assert_eq!(result.outcome, Outcome::Placed { base: 0x4080_0000_00 });
    assert_eq!(result.verdict, Some(Verdict::Pass));
    assert!(result.pair_invoked);
    assert!(card.bridge_writes.is_empty(), "Move writes no bridge registers");
    assert_eq!(card.vram0, initial_vram);
    let marker = marker_for(initial_vram);
    assert_eq!(
        card.bar1_mem_writes,
        vec![(0x4080_0000_00, marker), (0x4080_0000_00, initial_vram)]
    );
}
