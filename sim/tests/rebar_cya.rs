//! Behavioral mock for the `rebar_route = cya_cfg` activation route
//! (Cyridd/cmpunlocker activation registers on the XVE MMIO page). Mirrors
//! `loader/src/tx.rs::run_rebar_cya_cfg`:
//!
//!   CYA 0x88724: read-only for the log, NEVER written
//!     (1f07 bench: write 0x30 reads back stock 0x08; CFG alone worked)
//!   CFG 0x88dcc = (stock & ~0xf) | 0x80000000 | selector
//!     selector comes from the right-hand advertise field: top size_idx =
//!     advertise + 6, selector = top - 6 = advertise; advertise=0 skips CFG
//!   CAP 0x88bbc guard (bit size_idx+4 must be set; select=0 skips it)
//!   CTL 0x88bc0 = size_idx << 8 (same control register as xve_pair; select=0
//!     skips it)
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

fn run_cya_cfg(fake: &mut FakeXve, size_idx: u32, adv_field: u32) -> Result<(), &'static str> {
    let write_sel = size_idx != 0;
    let write_cfg = adv_field != 0;
    if write_sel && !(6..=21).contains(&size_idx) {
        return Err("size-domain");
    }
    if !write_cfg && !write_sel {
        return Err("no-side");
    }
    let selector = if write_cfg {
        let top = adv_field.checked_add(6).ok_or("advertise-domain")?;
        if !(6..=21).contains(&top) {
            return Err("advertise-domain");
        }
        adv_field
    } else {
        0
    };

    let old_cfg = fake.read(CFG);
    let old_ctl = fake.read(CTL);
    let new_cfg = (old_cfg & !CFG_SEL_MASK) | CFG_ENABLE | selector;

    // CYA read for the log only; never written on this route.
    let _old_cya = fake.read(CYA);

    if write_cfg {
        fake.write(CFG, new_cfg);
        let rb_cfg = fake.read(CFG);
        if rb_cfg & (CFG_ENABLE | CFG_SEL_MASK) != CFG_ENABLE | selector {
            restore(fake, false, 0, true, old_cfg);
            return Err("cfg-readback");
        }
    }
    let mask = fake.read(CAP);
    if write_sel && mask & (1u32 << (size_idx + 4)) == 0 {
        restore(fake, false, 0, write_cfg, old_cfg);
        return Err("mask-refusal");
    }
    if write_sel {
        let new_ctl = (old_ctl & !CTL_SIZE_MASK) | (size_idx << 8);
        fake.write(CTL, new_ctl);
        if fake.read(CTL) != new_ctl {
            restore(fake, true, old_ctl, write_cfg, old_cfg);
            return Err("ctl-readback");
        }
    }
    Ok(())
}

#[test]
fn cfg_only_success_writes_cfg_then_control_and_never_touches_cya() {
    let mut fake = FakeXve::stock_1f07();
    assert_eq!(run_cya_cfg(&mut fake, 13, 7), Ok(()));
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
    // matching selector from advertise field 8 (top size_idx 14) and CAP
    // mask 0x7fc00.
    let mut fake = FakeXve::stock_1f07();
    assert_eq!(run_cya_cfg(&mut fake, 14, 8), Ok(()));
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
fn advertise_selector_comes_from_right_side_asymmetric() {
    // `rebar = 11/9`: select 2 GiB, advertise top size_idx 9+6=15 (32 GiB).
    // CFG selector must be 9 (the advertise field), not select-6 (5).
    let mut fake = FakeXve::stock_1f07();
    assert_eq!(run_cya_cfg(&mut fake, 11, 9), Ok(()));
    assert_eq!(fake.cfg, 0x8000_0009);
    assert_eq!(fake.cap, 0x000f_fc00);
    assert_eq!(fake.size_idx(), 11);
    assert_eq!(
        fake.journal,
        vec![
            (CFG, 0x8000_0009),
            (CTL, (0x0801 & !CTL_SIZE_MASK) | (11 << 8)),
        ]
    );
}

#[test]
fn advertise_only_writes_cfg_without_touching_control() {
    let mut fake = FakeXve::stock_1f07();
    assert_eq!(run_cya_cfg(&mut fake, 0, 7), Ok(()));
    assert_eq!(fake.cfg, 0x8000_0007);
    assert_eq!(fake.cap, 0x0003_fc00);
    assert_eq!(fake.ctl, 0x0801);
    assert_eq!(fake.journal, vec![(CFG, 0x8000_0007)]);
}

#[test]
fn select_only_skips_cfg_and_guards_stock_mask() {
    let mut fake = FakeXve::stock_1f07();
    assert_eq!(run_cya_cfg(&mut fake, 13, 0), Err("mask-refusal"));
    assert_eq!(fake.cfg, 0x02);
    assert_eq!(fake.ctl, 0x0801);
    assert!(fake.journal.is_empty());

    let mut fake = FakeXve::stock_1f07();
    fake.cap = 0x0003_fc00; // stock CAP already advertises 8 GiB
    assert_eq!(run_cya_cfg(&mut fake, 13, 0), Ok(()));
    assert_eq!(fake.cfg, 0x02);
    assert_eq!(fake.size_idx(), 13);
    assert_eq!(fake.journal, vec![(CTL, (0x0801 & !CTL_SIZE_MASK) | (13 << 8))]);
}

#[test]
fn cfg_readback_rejection_restores_cfg_and_leaves_control_stock() {
    let mut fake = FakeXve::stock_1f07();
    fake.reject_cfg = true;
    assert_eq!(run_cya_cfg(&mut fake, 13, 7), Err("cfg-readback"));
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
    assert_eq!(run_cya_cfg(&mut fake, 13, 7), Err("mask-refusal"));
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
    assert_eq!(run_cya_cfg(&mut fake, 13, 7), Err("ctl-readback"));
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
fn size_and_advertise_domain_refusals_are_zero_write() {
    let mut fake = FakeXve::stock_1f07();
    assert_eq!(run_cya_cfg(&mut fake, 5, 7), Err("size-domain"));
    assert_eq!(run_cya_cfg(&mut fake, 22, 7), Err("size-domain"));
    assert_eq!(run_cya_cfg(&mut fake, 13, 16), Err("advertise-domain"));
    assert_eq!(run_cya_cfg(&mut fake, 0, 0), Err("no-side"));
    assert!(fake.journal.is_empty());
}
