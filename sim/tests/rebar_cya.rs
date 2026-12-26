//! Behavioral mock for the `rebar_route = cya_cfg` activation route
//! (Cyridd/cmpunlocker activation registers on the XVE MMIO page). Mirrors
//! `loader/src/tx.rs::run_rebar_cya_cfg`:
//!
//!   CYA 0x88724: read-only for the log, NEVER written
//!     (1f07 bench: write 0x30 reads back stock 0x08; CFG alone worked)
//!   CFG 0x88dcc = (stock & ~0xf) | 0x80000000 | (size_idx - 6)
//!   CAP 0x88bbc guard (bit size_idx+4 must be set)
//!   CTL 0x88bc0 = size_idx << 8 (same control register as xve_pair)
//!
//! Any failed readback/guard restores in reverse order (CTL -> CFG) and
//! verifies every restored value. No SKU allowlist is modelled: the stock
//! 1f07 values (CYA 0x08 / CFG 0x02 / CAP 0x1c00) are just a starting point.

const CYA: u32 = 0x0008_8724;
const CFG: u32 = 0x0008_8dcc;
const CAP: u32 = 0x0008_8bbc;
const CTL: u32 = 0x0008_8bc0;

const CFG_ENABLE: u32 = 0x8000_0000;
const CFG_SEL_MASK: u32 = 0x0000_000f;
const CTL_SIZE_MASK: u32 = 0x0000_1f00;

fn mask_for_selector(selector: u32) -> u32 {
    ((1u32 << (selector + 1)) - 1) << 10
}

#[derive(Debug, Clone)]
struct FakeXve {
    cya: u32,
    cfg: u32,
    cap: u32,
    ctl: u32,
    cap_when_disabled: u32,
    journal: Vec<(u32, u32)>,
    reject_cfg: bool,
    reject_ctl: bool,
    freeze_cap: bool,
}

impl FakeXve {
    fn stock_1f07() -> Self {
        Self {
            cya: 0x08,
            cfg: 0x02,
            cap: 0x1c00,
            ctl: 0x0801,
            cap_when_disabled: 0x1c00,
            journal: Vec::new(),
            reject_cfg: false,
            reject_ctl: false,
            freeze_cap: false,
        }
    }

    fn read(&self, off: u32) -> u32 {
        match off {
            CYA => self.cya,
            CFG => self.cfg,
            CAP => self.cap,
            CTL => self.ctl,
            _ => 0xffff_ffff,
        }
    }

    fn write(&mut self, off: u32, v: u32) {
        self.journal.push((off, v));
        match off {
            CFG if !self.reject_cfg => {
                self.cfg = v;
                if !self.freeze_cap {
                    self.cap = if v & CFG_ENABLE != 0 {
                        mask_for_selector(v & CFG_SEL_MASK)
                    } else {
                        self.cap_when_disabled
                    };
                }
            }
            CTL if !self.reject_ctl => self.ctl = v,
            _ => {}
        }
    }

    fn size_idx(&self) -> u32 {
        (self.ctl >> 8) & 0x1f
    }
}

fn restore(fake: &mut FakeXve, wrote_ctl: bool, old_ctl: u32, wrote_cfg: bool, old_cfg: u32) -> bool {
    let mut ok = true;
    if wrote_ctl {
        fake.write(CTL, old_ctl);
        ok &= fake.read(CTL) == old_ctl;
    }
    if wrote_cfg {
        fake.write(CFG, old_cfg);
        ok &= fake.read(CFG) == old_cfg;
    }
    ok
}

fn run_cya_cfg(fake: &mut FakeXve, size_idx: u32) -> Result<(), &'static str> {
    if !(6..=21).contains(&size_idx) {
        return Err("size-domain");
    }
    let selector = size_idx - 6;
    let old_cfg = fake.read(CFG);
    let old_ctl = fake.read(CTL);
    let new_cfg = (old_cfg & !CFG_SEL_MASK) | CFG_ENABLE | selector;

    // CYA read for the log only; never written on this route.
    let _old_cya = fake.read(CYA);

    fake.write(CFG, new_cfg);
    let rb_cfg = fake.read(CFG);
    if rb_cfg & (CFG_ENABLE | CFG_SEL_MASK) != CFG_ENABLE | selector {
        restore(fake, false, 0, true, old_cfg);
        return Err("cfg-readback");
    }
    let mask = fake.read(CAP);
    if mask & (1u32 << (size_idx + 4)) == 0 {
        restore(fake, false, 0, true, old_cfg);
        return Err("mask-refusal");
    }
    let new_ctl = (old_ctl & !CTL_SIZE_MASK) | (size_idx << 8);
    fake.write(CTL, new_ctl);
    if fake.read(CTL) != new_ctl {
        restore(fake, true, old_ctl, true, old_cfg);
        return Err("ctl-readback");
    }
    Ok(())
}

#[test]
fn cfg_only_success_writes_cfg_then_control_and_never_touches_cya() {
    let mut fake = FakeXve::stock_1f07();
    assert_eq!(run_cya_cfg(&mut fake, 13), Ok(()));
    assert_eq!(fake.cya, 0x08); // CYA untouched
    assert_eq!(fake.cfg, 0x8000_0007);
    assert_eq!(fake.cap, 0x0003_fc00);
    assert_eq!(fake.size_idx(), 13);
    // No CYA write and no advertise-pair 0x88610 write.
    assert_eq!(
        fake.journal,
        vec![
            (CFG, 0x8000_0007),
            (CTL, (0x0801 & !CTL_SIZE_MASK) | (13 << 8)),
        ]
    );
}

#[test]
fn cfg_only_16g_selector_8_matches_field_result() {
    // Bench 2026-12-26: `rebar = 14/8` under cya_cfg unlocks to 16 GiB BAR1,
    // matching selector = size_idx - 6 = 8 and CAP mask 0x7fc00.
    let mut fake = FakeXve::stock_1f07();
    assert_eq!(run_cya_cfg(&mut fake, 14), Ok(()));
    assert_eq!(fake.cya, 0x08);
    assert_eq!(fake.cfg, 0x8000_0008);
    assert_eq!(fake.cap, 0x0007_fc00);
    assert_eq!(fake.size_idx(), 14);
    assert_eq!(
        fake.journal,
        vec![
            (CFG, 0x8000_0008),
            (CTL, (0x0801 & !CTL_SIZE_MASK) | (14 << 8)),
        ]
    );
}

#[test]
fn cfg_readback_rejection_restores_cfg_and_leaves_control_stock() {
    let mut fake = FakeXve::stock_1f07();
    fake.reject_cfg = true;
    assert_eq!(run_cya_cfg(&mut fake, 13), Err("cfg-readback"));
    assert_eq!(fake.cya, 0x08);
    assert_eq!(fake.cfg, 0x02);
    assert_eq!(fake.cap, 0x1c00);
    assert_eq!(fake.ctl, 0x0801);
    assert!(fake.journal.iter().all(|&(off, _)| off != CTL));
    assert_eq!(fake.journal, vec![(CFG, 0x8000_0007), (CFG, 0x02)]);
}

#[test]
fn mask_refusal_restores_cfg_and_leaves_control_stock() {
    let mut fake = FakeXve::stock_1f07();
    fake.freeze_cap = true; // CFG readback succeeds but CAP never widens
    assert_eq!(run_cya_cfg(&mut fake, 13), Err("mask-refusal"));
    assert_eq!(fake.cya, 0x08);
    assert_eq!(fake.cfg, 0x02);
    assert_eq!(fake.cap, 0x1c00);
    assert_eq!(fake.ctl, 0x0801);
    assert!(fake.journal.iter().all(|&(off, _)| off != CTL));
    assert_eq!(fake.journal, vec![(CFG, 0x8000_0007), (CFG, 0x02)]);
}

#[test]
fn control_readback_failure_restores_ctl_then_cfg_in_reverse_order() {
    let mut fake = FakeXve::stock_1f07();
    fake.reject_ctl = true;
    assert_eq!(run_cya_cfg(&mut fake, 13), Err("ctl-readback"));
    assert_eq!(fake.cya, 0x08);
    assert_eq!(fake.cfg, 0x02);
    assert_eq!(fake.cap, 0x1c00);
    assert_eq!(fake.ctl, 0x0801);
    let new_ctl = (0x0801 & !CTL_SIZE_MASK) | (13 << 8);
    assert_eq!(
        fake.journal,
        vec![
            (CFG, 0x8000_0007),
            (CTL, new_ctl),
            (CTL, 0x0801),
            (CFG, 0x02),
        ]
    );
}

#[test]
fn size_domain_refusal_is_zero_write() {
    let mut fake = FakeXve::stock_1f07();
    assert_eq!(run_cya_cfg(&mut fake, 5), Err("size-domain"));
    assert_eq!(run_cya_cfg(&mut fake, 22), Err("size-domain"));
    assert!(fake.journal.is_empty());
}
