//! Host-side tests for `loader/src/acpi_crs_core.rs` via `#[path]`.
//!
//! Real-table gold tests use the archived Z170-A DSDT/SSDT-01 dump
//! (`docs/evidence/tu106-1f07-acpi-dump/`). The synthetic NVS values are
//! the Z170-A 64 GiB high MMIO pool at 128 GiB (`M64B`/`M64L`), and the
//! PCI config space is zeroed (PXSZ=0, PM*/hotplug fields clear).
//!
//! The rest of the suite builds small synthetic AML tables for the
//! evaluator safety/correctness matrix: declaration bounds, host gating,
//! OSYS provenance, `_ADR` (Name/Method), `^` prefixes, multi-root state
//! isolation/ambiguity, duplicate namespaces, wide fields, malformed
//! package lengths, and strict high-window validation.

extern crate alloc;

#[path = "../../loader/src/acpi_scan_core.rs"]
mod acpi_scan_core;
#[path = "../../loader/src/acpi_crs_core.rs"]
mod acpi_crs_core;

use acpi_crs_core::{
    declared_qword_memory_windows, evaluate_root_crs, evaluate_root_crs_seg, high_memory_window,
    range_is_covered, tables_checksum_ok, validate_trusted_pool,
    validated_high_memory_window, window_overlaps_ranges, CrsError, CrsHost, ValidatedHighWindow,
};
use reswin::crs::Confidence;
use reswin::desc::{MemKind, Resource, ResType};
use reswin::map::Window;
use std::collections::BTreeMap;

struct FakeHost {
    mem: BTreeMap<u64, u8>,
    cfg: [u8; 256],
    bdf: (u8, u8, u8),
    sys_reads: usize,
    cfg_reads: usize,
}

impl FakeHost {
    fn new() -> Self {
        Self {
            mem: BTreeMap::new(),
            cfg: [0u8; 256],
            bdf: (0, 0, 0),
            sys_reads: 0,
            cfg_reads: 0,
        }
    }
    fn with_bdf(bdf: (u8, u8, u8)) -> Self {
        let mut h = Self::new();
        h.bdf = bdf;
        h
    }
    fn write_mem(&mut self, addr: u64, data: &[u8]) {
        for (i, &b) in data.iter().enumerate() {
            self.mem.insert(addr + i as u64, b);
        }
    }
    fn write_cfg(&mut self, off: usize, data: &[u8]) {
        self.cfg[off..off + data.len()].copy_from_slice(data);
    }
}

impl CrsHost for FakeHost {
    fn read_system_memory(&mut self, addr: u64, out: &mut [u8]) -> Result<(), ()> {
        self.sys_reads += 1;
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = *self.mem.get(&(addr + i as u64)).ok_or(())?;
        }
        Ok(())
    }
    fn read_pci_config(
        &mut self,
        bus: u8,
        dev: u8,
        fun: u8,
        offset: u16,
        out: &mut [u8],
    ) -> Result<(), ()> {
        self.cfg_reads += 1;
        if (bus, dev, fun) != self.bdf {
            return Err(());
        }
        let start = offset as usize;
        if start + out.len() > self.cfg.len() {
            return Err(());
        }
        out.copy_from_slice(&self.cfg[start..start + out.len()]);
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Gold Z170-A tables
// ---------------------------------------------------------------------------

fn z170_tables() -> (Vec<u8>, Vec<u8>) {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let dsdt = std::fs::read(format!("{root}/docs/evidence/tu106-1f07-acpi-dump/dsdt.aml"))
        .expect("dsdt.aml");
    let ssdt = std::fs::read(format!(
        "{root}/docs/evidence/tu106-1f07-acpi-dump/ssdt-01.aml"
    ))
    .expect("ssdt-01.aml");
    (dsdt, ssdt)
}

const GNVS_BASE: u64 = 0x3E43_7000;
const SANV_BASE: u64 = 0x3E43_C358;
const SANV_M64B_OFF: u64 = 0xd7;
const SANV_M64L_OFF: u64 = 0xdf;

fn z170_host(osys: u16, m64b: u64, m64l: u64) -> FakeHost {
    let mut h = FakeHost::new();
    h.write_mem(GNVS_BASE, &vec![0u8; 0x6b3]);
    h.write_mem(SANV_BASE, &vec![0u8; 0x1fa]);
    h.write_mem(GNVS_BASE, &osys.to_le_bytes());
    if m64b != 0 {
        h.write_mem(SANV_BASE + SANV_M64B_OFF, &m64b.to_le_bytes());
    }
    if m64l != 0 {
        h.write_mem(SANV_BASE + SANV_M64L_OFF, &m64l.to_le_bytes());
    }
    h
}

fn raw_qword_mem(resources: &[Resource]) -> Vec<&Resource> {
    resources
        .iter()
        .filter(|r| r.is_memory() && r.bits64 && r.len > 0)
        .collect()
}

#[test]
fn z170_crs_evaluates_the_nvs_high_pool_with_windows_osys_override() {
    let (dsdt, ssdt) = z170_tables();
    let mut host = z170_host(0x03e8, 0x20_0000_0000, 0x10_0000_0000);
    let eval = evaluate_root_crs(
        &[dsdt.as_slice(), ssdt.as_slice()],
        1,
        &mut host,
        Some(0x07df),
    )
    .expect("evaluate _CRS");
    assert!(eval.method);
    // Regression guard: the Z170-A BUF0 template ends with the firmware
    // convention `79 00` (EndTag checksum byte 0, template sum nonzero).
    // This must stay structurally clean or Stage B loses its evaluated
    // _CRS ceiling and falsely refuses expansion.
    assert!(eval.template_clean);
    assert_eq!(eval.root_path, vec!["_SB_", "PCI0"]);
    assert!(eval.osys_override_used);
    let qwords = raw_qword_mem(&eval.resources);
    assert_eq!(qwords.len(), 1);
    let q = qwords[0];
    assert_eq!(q.base, 0x20_0000_0000);
    assert_eq!(q.len, 0x10_0000_0000);
    assert_eq!(q.max, 0x2f_ffff_ffff);
    // Z170-A's QWordMemory template is non-prefetchable (specific 0x01).
    // It is still a shape-valid 64-bit high window, so it is accepted as a
    // Medium-confidence automatic ceiling candidate (prefetchable=false).
    assert_eq!(q.mem, MemKind::NonPrefetch);
    let expected = Window::from_start_len(0x20_0000_0000, 0x10_0000_0000).unwrap();
    assert_eq!(
        validated_high_memory_window(&eval.resources),
        Ok(Some(ValidatedHighWindow {
            window: expected,
            prefetchable: false,
        }))
    );
    assert_eq!(high_memory_window(&eval.resources), Some(expected));
    // The same descriptor is declaration evidence for the operator pin
    // cross-check (96GB/64GB must be rejected, 128GB/64GB allowed).
    let declared = declared_qword_memory_windows(&eval.resources).expect("declared windows");
    assert_eq!(declared, vec![expected]);
    assert!(host.sys_reads > 0);
    assert!(host.cfg_reads > 0);
}

#[test]
fn z170_crs_without_override_uses_legacy_xbuf_and_hides_the_qword_window() {
    let (dsdt, ssdt) = z170_tables();
    let mut host = z170_host(0x03e8, 0x20_0000_0000, 0x10_0000_0000);
    let eval = evaluate_root_crs(&[dsdt.as_slice(), ssdt.as_slice()], 0, &mut host, None)
        .expect("evaluate _CRS legacy branch");
    assert!(!eval.osys_override_used);
    assert!(raw_qword_mem(&eval.resources).is_empty());
    assert!(high_memory_window(&eval.resources).is_none());
}

#[test]
fn z170_crs_with_memory_osys_windows_value_needs_no_override() {
    let (dsdt, ssdt) = z170_tables();
    let mut host = z170_host(0x07df, 0x20_0000_0000, 0x10_0000_0000);
    let eval = evaluate_root_crs(&[dsdt.as_slice(), ssdt.as_slice()], 0, &mut host, None)
        .expect("evaluate _CRS with OSYS already set");
    assert!(!eval.osys_override_used);
    let qwords = raw_qword_mem(&eval.resources);
    assert_eq!(qwords.len(), 1);
    assert_eq!(qwords[0].base, 0x20_0000_0000);
    assert_eq!(qwords[0].len, 0x10_0000_0000);
    // Same non-prefetchable gold descriptor as above: accepted as a
    // Medium-confidence high window (not rejected).
    assert_eq!(
        high_memory_window(&eval.resources),
        Window::from_start_len(0x20_0000_0000, 0x10_0000_0000)
    );
}

#[test]
fn z170_crs_zero_m64l_yields_no_high_window() {
    let (dsdt, ssdt) = z170_tables();
    let mut host = z170_host(0x07df, 0x20_0000_0000, 0);
    let eval = evaluate_root_crs(&[dsdt.as_slice(), ssdt.as_slice()], 0, &mut host, None)
        .expect("evaluate _CRS with M64L=0");
    assert!(high_memory_window(&eval.resources).is_none());
}

#[test]
fn tables_checksum_ok_flags_bad_table_without_dropping_it() {
    let (dsdt, ssdt) = z170_tables();
    assert!(tables_checksum_ok(&[dsdt.as_slice(), ssdt.as_slice()]));
    let mut bad = dsdt.clone();
    let off = bad.len() / 2;
    bad[off] ^= 0x5a;
    assert!(!tables_checksum_ok(&[bad.as_slice(), ssdt.as_slice()]));
    assert!(!tables_checksum_ok(&[&b"short"[..]]));
}

#[test]
fn missing_host_memory_fails_closed() {
    let (dsdt, ssdt) = z170_tables();
    // GNVS/SANV backing memory is absent -> field reads must fail, never
    // silently return zero or a guessed pool.
    let mut host = FakeHost::new();
    let err = evaluate_root_crs(
        &[dsdt.as_slice(), ssdt.as_slice()],
        0,
        &mut host,
        Some(0x07df),
    )
    .expect_err("must fail without NVS memory");
    assert!(matches!(err, CrsError::HostRead | CrsError::Ctx(_)));
}

// ---------------------------------------------------------------------------
// AML / table construction helpers
// ---------------------------------------------------------------------------

fn encode_pkg_len(total: usize) -> Vec<u8> {
    if total < 64 {
        vec![total as u8]
    } else if total < 0x1000 {
        vec![
            0x40 | ((total & 0x0f) as u8),
            ((total >> 4) & 0xff) as u8,
        ]
    } else if total < 0x100000 {
        vec![
            0x80 | ((total & 0x0f) as u8),
            ((total >> 4) & 0xff) as u8,
            ((total >> 12) & 0xff) as u8,
        ]
    } else {
        panic!("test pkg length too large")
    }
}

fn pkg(body_len: usize) -> Vec<u8> {
    let mut extra = 1usize;
    loop {
        let enc = encode_pkg_len(body_len + extra);
        if enc.len() == extra {
            return enc;
        }
        extra += 1;
    }
}

/// PkgLength-shaped integer value (used by FieldList ReservedField/NamedField).
fn pkg_bits(bits: usize) -> Vec<u8> {
    encode_pkg_len(bits)
}

fn int_const(v: u64) -> Vec<u8> {
    if v == 0 {
        vec![0x00]
    } else if v == 1 {
        vec![0x01]
    } else if v <= 0xff {
        vec![0x0A, v as u8]
    } else if v <= 0xffff {
        let mut o = vec![0x0B];
        o.extend_from_slice(&(v as u16).to_le_bytes());
        o
    } else if v <= 0xffff_ffff {
        let mut o = vec![0x0C];
        o.extend_from_slice(&(v as u32).to_le_bytes());
        o
    } else {
        let mut o = vec![0x0E];
        o.extend_from_slice(&v.to_le_bytes());
        o
    }
}

fn dword_const(v: u32) -> Vec<u8> {
    let mut o = vec![0x0C];
    o.extend_from_slice(&v.to_le_bytes());
    o
}

fn name_op(name: &[u8], val: &[u8]) -> Vec<u8> {
    assert!(name.len() >= 4);
    let mut v = vec![0x08];
    v.extend_from_slice(name);
    v.extend_from_slice(val);
    v
}

fn method_op(name: &[u8], flags: u8, body: &[u8]) -> Vec<u8> {
    let mut inner = name.to_vec();
    inner.push(flags);
    inner.extend_from_slice(body);
    let mut v = vec![0x14];
    v.extend(pkg(inner.len()));
    v.extend(inner);
    v
}

fn device_op(name: &[u8], body: &[u8]) -> Vec<u8> {
    let mut inner = name.to_vec();
    inner.extend_from_slice(body);
    let mut v = vec![0x5B, 0x82];
    v.extend(pkg(inner.len()));
    v.extend(inner);
    v
}

fn scope_op(name: &[u8], body: &[u8]) -> Vec<u8> {
    let mut inner = name.to_vec();
    inner.extend_from_slice(body);
    let mut v = vec![0x10];
    v.extend(pkg(inner.len()));
    v.extend(inner);
    v
}

fn buffer_op(data: &[u8]) -> Vec<u8> {
    let mut inner = int_const(data.len() as u64);
    inner.extend_from_slice(data);
    let mut v = vec![0x11];
    v.extend(pkg(inner.len()));
    v.extend(inner);
    v
}

fn return_expr(expr: &[u8]) -> Vec<u8> {
    let mut v = vec![0xA4];
    v.extend_from_slice(expr);
    v
}

fn store_expr(src: &[u8], target: u8) -> Vec<u8> {
    let mut v = vec![0x70];
    v.extend_from_slice(src);
    v.push(target);
    v
}

fn if_eq_return(name: &[u8], lit: &[u8], then_expr: &[u8], else_expr: &[u8]) -> Vec<u8> {
    let mut pred = vec![0x93];
    pred.extend_from_slice(name);
    pred.extend_from_slice(lit);
    let then_ret = return_expr(then_expr);
    let else_ret = return_expr(else_expr);
    let mut if_body = pred;
    if_body.extend_from_slice(&then_ret);
    let mut out = vec![0xA0];
    out.extend(pkg(if_body.len()));
    out.extend(if_body);
    out.push(0xA1);
    out.extend(pkg(else_ret.len()));
    out.extend(else_ret);
    out
}

fn op_region(name: &[u8], space: u8, base: &[u8], len: &[u8]) -> Vec<u8> {
    assert_eq!(name.len(), 4);
    let mut v = vec![0x5B, 0x80];
    v.extend_from_slice(name);
    v.push(space);
    v.extend_from_slice(base);
    v.extend_from_slice(len);
    v
}

fn field_entry_named(name: &[u8], bits: usize) -> Vec<u8> {
    assert_eq!(name.len(), 4);
    let mut v = name.to_vec();
    v.extend(pkg_bits(bits));
    v
}

fn field_entry_reserved(bits: usize) -> Vec<u8> {
    let mut v = vec![0x00];
    v.extend(pkg_bits(bits));
    v
}

fn field_op(region: &[u8], field_list: &[u8]) -> Vec<u8> {
    assert_eq!(region.len(), 4);
    let mut inner = region.to_vec();
    inner.push(0x10); // FieldFlags (ignored by evaluator)
    inner.extend_from_slice(field_list);
    let mut v = vec![0x5B, 0x81];
    v.extend(pkg(inner.len()));
    v.extend(inner);
    v
}

fn table(body: &[u8]) -> Vec<u8> {
    let mut t = vec![0u8; 36];
    t[0..4].copy_from_slice(b"DSDT");
    let total = (36 + body.len()) as u32;
    t[4..8].copy_from_slice(&total.to_le_bytes());
    t[8] = 2; // ACPI revision 2
    t.extend_from_slice(body);
    t
}

fn qword_desc(base: u64, len: u64, prefetch: bool) -> Vec<u8> {
    let max = base.checked_add(len - 1).expect("qword desc range");
    let mut v = vec![0u8; 46];
    v[0] = 0x8A;
    v[1..3].copy_from_slice(&43u16.to_le_bytes());
    v[3] = 0; // memory
    v[4] = 0x0c; // fixed min/max general flags
    v[5] = if prefetch { 0x07 } else { 0x03 };
    v[14..22].copy_from_slice(&base.to_le_bytes());
    v[22..30].copy_from_slice(&max.to_le_bytes());
    v[38..46].copy_from_slice(&len.to_le_bytes());
    v
}

fn bus_desc(min: u16, len: u16) -> Vec<u8> {
    let mut v = vec![0u8; 16];
    v[0] = 0x88; // Word Address Space
    v[1..3].copy_from_slice(&13u16.to_le_bytes());
    v[3] = 2; // bus
    v[8..10].copy_from_slice(&min.to_le_bytes());
    v[10..12].copy_from_slice(&(min.saturating_add(len).saturating_sub(1)).to_le_bytes());
    v[14..16].copy_from_slice(&len.to_le_bytes());
    v
}

fn template_with(descs: &[Vec<u8>]) -> Vec<u8> {
    let mut t = Vec::new();
    for d in descs {
        t.extend_from_slice(d);
    }
    t.push(0x79); // EndTag
    let sum = t.iter().fold(0u8, |a, &b| a.wrapping_add(b));
    t.push(0u8.wrapping_sub(sum));
    t
}

const GOOD_BASE: u64 = 0x20_0000_0000;
const BAD_BASE: u64 = 0x10_0000_0000;
const HIGH_LEN: u64 = 0x10_0000_0000;

fn good_template() -> Vec<u8> {
    template_with(&[qword_desc(GOOD_BASE, HIGH_LEN, true)])
}

fn bad_template() -> Vec<u8> {
    template_with(&[qword_desc(BAD_BASE, HIGH_LEN, true)])
}

fn good_buffer() -> Vec<u8> {
    buffer_op(&good_template())
}

fn bad_buffer() -> Vec<u8> {
    buffer_op(&bad_template())
}

fn root_hid() -> Vec<u8> {
    name_op(b"_HID", &dword_const(0x080A_D041)) // PNP0A08
}

/// Root Device(PCI0) with `_HID`, optional extra termlist, and `_CRS`.
fn root_device_table(extra: &[u8], method_body: &[u8]) -> Vec<u8> {
    let mut body = root_hid();
    body.extend_from_slice(extra);
    body.extend(method_op(b"_CRS", 0, method_body));
    table(&device_op(b"PCI0", &body))
}

fn static_crs_table(with_hid: bool, template: &[u8]) -> Vec<u8> {
    let mut term = Vec::new();
    if with_hid {
        term.extend(root_hid());
    }
    term.extend(name_op(b"_CRS", &buffer_op(template)));
    table(&scope_op(b"_SB_", &term))
}

fn eval_err_msg(err: CrsError) -> String {
    match err {
        CrsError::Eval(m) => m.to_string(),
        CrsError::Ctx(m) => m,
        other => panic!("expected evaluator error, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// Synthetic evaluator tests
// ---------------------------------------------------------------------------

#[test]
fn static_name_crs_is_evaluated_without_method_support() {
    let template = template_with(&[qword_desc(0x40_0000_0000, 0x20_0000_0000, true)]);
    let table = static_crs_table(true, &template);
    let mut host = FakeHost::new();
    let eval = evaluate_root_crs(&[table.as_slice()], 0, &mut host, Some(0x07df))
        .expect("static _CRS");
    assert!(!eval.method);
    assert!(eval.template_clean);
    assert_eq!(eval.root_path, vec!["_SB_"]);
    assert!(!eval.osys_override_used);
    let win = high_memory_window(&eval.resources).expect("qword window");
    assert_eq!(win.start, 0x40_0000_0000);
    assert_eq!(win.end, 0x5f_ffff_ffff);
}

#[test]
fn malformed_template_keeps_prefix_but_marks_eval_unclean() {
    let mut template = qword_desc(0x40_0000_0000, 0x20_0000_0000, true);
    template.extend_from_slice(&[0x8A, 0x05]); // truncated tail, no EndTag
    let table = static_crs_table(true, &template);
    let mut host = FakeHost::new();
    let eval = evaluate_root_crs(&[table.as_slice()], 0, &mut host, Some(0x07df))
        .expect("prefix retained for diagnostics");
    assert!(!eval.template_clean);
    assert_eq!(eval.resources.len(), 1);
    // A producer bridge's nonzero Translation is valid (ACPI 6.4
    // 6.4.3.5.1): _MIN/_MAX shift to primary-side addresses and the
    // template stays clean.
    let mut trans = qword_desc(0x40_0000_0000, 0x20_0000_0000, true);
    trans[30..38].copy_from_slice(&0x1000_0000u64.to_le_bytes());
    let template = template_with(&[trans]);
    let table = static_crs_table(true, &template);
    let eval = evaluate_root_crs(&[table.as_slice()], 0, &mut host, Some(0x07df))
        .expect("translated prefix");
    assert!(eval.template_clean);
    assert_eq!(
        high_memory_window(&eval.resources).unwrap().start,
        0x40_1000_0000
    );
}

#[test]
fn malformed_pkglength_fails_closed() {
    // Return(BufferOp <PkgLength=0x3F but no package bytes>) -> overrun.
    let method_body = vec![0xA4, 0x11, 0x3F];
    let table = root_device_table(&[], &method_body);
    let mut host = FakeHost::new();
    let err = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect_err("malformed PkgLength must fail closed");
    assert!(
        matches!(err, CrsError::Eval(_) | CrsError::Ctx(_)),
        "got {err:?}"
    );
}

#[test]
fn field_beyond_declared_region_length_is_rejected() {
    // Region is 16 bytes (128 bits); field starts at bit 120 and spans 16
    // -> ends at 136 > 128. Referencing it must error, not read past.
    let mut fields = field_entry_reserved(120);
    fields.extend(field_entry_named(b"VAL_", 16));
    let mut extra = op_region(b"REG_", 0, &int_const(0x4000), &int_const(16));
    extra.extend(field_op(b"REG_", &fields));
    let mut method_body = store_expr(b"VAL_", 0x60); // Store(VAL_, Local0)
    method_body.extend(return_expr(&good_buffer()));
    let table = root_device_table(&extra, &method_body);
    let mut host = FakeHost::new();
    host.write_mem(0x4000, &vec![0u8; 32]);
    let err = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect_err("field beyond region must be rejected");
    let m = eval_err_msg(err);
    assert!(m.contains("region"), "got {m}");
}

#[test]
fn field_within_declared_region_reads_host_memory() {
    let mut extra = op_region(b"REG_", 0, &int_const(0x4000), &int_const(0x10));
    extra.extend(field_op(b"REG_", &field_entry_named(b"VAL_", 16)));
    let method_body =
        if_eq_return(b"VAL_", &int_const(0x1234), &good_buffer(), &bad_buffer());
    let table = root_device_table(&extra, &method_body);
    let mut host = FakeHost::new();
    host.write_mem(0x4000, &0x1234u16.to_le_bytes());
    let eval = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect("in-bounds field read");
    let win = high_memory_window(&eval.resources).expect("good window");
    assert_eq!(win.start, GOOD_BASE);
}

#[test]
fn increment_decrement_operators_return_new_value_and_update_target() {
    // B550I AMI DSDT builds `_MAX = base + (len - 1)` with AML
    // `Add(base, Decrement(Local0), target)`: Decrement must return the
    // decremented value (not the old one) and update the target. It also
    // uses Increment/Decrement in the same `_CRS` method shape.
    let mut method_body = store_expr(&int_const(0x100), 0x60); // Local0 = 0x100
    let mut add = vec![0x72];
    add.extend(int_const(GOOD_BASE));
    add.extend([0x76, 0x60]); // Decrement(Local0) -> 0xff
    add.push(0x61); // Store result in Local1
    method_body.extend(add);
    method_body.extend([0x75, 0x60]); // Increment(Local0) -> 0x100

    // If (LAnd(LEqual(Local1, GOOD_BASE + 0xff), LEqual(Local0, 0x100)))
    let mut pred = vec![0x90, 0x93, 0x61];
    pred.extend(int_const(GOOD_BASE + 0xff));
    pred.extend([0x93, 0x60]);
    pred.extend(int_const(0x100));
    let mut then = pred;
    then.extend(return_expr(&good_buffer()));
    let mut method_body_tail = vec![0xA0];
    method_body_tail.extend(pkg(then.len()));
    method_body_tail.extend(then);
    method_body_tail.push(0xA1);
    let else_ret = return_expr(&bad_buffer());
    method_body_tail.extend(pkg(else_ret.len()));
    method_body_tail.extend(else_ret);
    method_body.extend(method_body_tail);

    let table = root_device_table(&[], &method_body);
    let mut host = FakeHost::new();
    let eval = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect("Inc/Dec _CRS evaluation");
    assert_eq!(
        high_memory_window(&eval.resources),
        Some(Window::from_start_len(GOOD_BASE, HIGH_LEN).unwrap())
    );
}

#[test]
fn osys_override_applies_only_to_gnvs_sanv_systemmemory_fields() {
    // GNVS/SANV SystemMemory fields: override applies even with stale NVS.
    for reg in [&b"GNVS"[..], &b"SANV"[..]] {
        let extra = {
            let mut e = op_region(reg, 0, &int_const(0x5000), &int_const(0x20));
            e.extend(field_op(reg, &field_entry_named(b"OSYS", 16)));
            e
        };
        let method_body =
            if_eq_return(b"OSYS", &int_const(0x07df), &good_buffer(), &bad_buffer());
        let table = root_device_table(&extra, &method_body);
        let mut host = FakeHost::new();
        // Backing NVS holds the legacy value 0x03e8; override must win.
        host.write_mem(0x5000, &0x03e8u16.to_le_bytes());
        let eval = evaluate_root_crs(&[table.as_slice()], 0, &mut host, Some(0x07df))
            .expect("GNVS/SANV OSYS override");
        assert!(eval.osys_override_used);
        assert_eq!(
            high_memory_window(&eval.resources).unwrap().start,
            GOOD_BASE
        );
    }

    // Unrelated region named FOO: field named OSYS must NOT be overridden;
    // the backing value 0x03e8 selects the else branch.
    let extra = {
        let mut e = op_region(b"FOO_", 0, &int_const(0x5000), &int_const(0x20));
        e.extend(field_op(b"FOO_", &field_entry_named(b"OSYS", 16)));
        e
    };
    let method_body = if_eq_return(b"OSYS", &int_const(0x07df), &good_buffer(), &bad_buffer());
    let table = root_device_table(&extra, &method_body);
    let mut host = FakeHost::new();
    host.write_mem(0x5000, &0x03e8u16.to_le_bytes());
    let eval = evaluate_root_crs(&[table.as_slice()], 0, &mut host, Some(0x07df))
        .expect("unrelated OSYS field reads host memory");
    assert!(!eval.osys_override_used);
    assert_eq!(
        high_memory_window(&eval.resources).unwrap().start,
        BAD_BASE
    );

    // Region named GNVS but in PCI_Config space: not overlaid either.
    let extra = {
        let mut e = op_region(b"GNVS", 2, &int_const(0), &int_const(0x20));
        e.extend(field_op(b"GNVS", &field_entry_named(b"OSYS", 16)));
        e
    };
    let table = root_device_table(&extra, &method_body);
    let mut host = FakeHost::new();
    host.write_cfg(0, &0x03e8u16.to_le_bytes());
    let eval = evaluate_root_crs(&[table.as_slice()], 0, &mut host, Some(0x07df))
        .expect("GNVS PCI_Config field reads config");
    assert!(!eval.osys_override_used);
    assert_eq!(
        high_memory_window(&eval.resources).unwrap().start,
        BAD_BASE
    );
}

#[test]
fn pci_config_region_bounds_and_offsets_are_enforced() {
    // Field at byte 16 in a 16-byte region -> beyond declared region.
    let mut fields = field_entry_reserved(128);
    fields.extend(field_entry_named(b"VAL_", 8));
    let extra = {
        let mut e = op_region(b"CFG_", 2, &int_const(0), &int_const(0x10));
        e.extend(field_op(b"CFG_", &fields));
        e
    };
    let mut method_body = store_expr(b"VAL_", 0x60);
    method_body.extend(return_expr(&good_buffer()));
    let table = root_device_table(&extra, &method_body);
    let mut host = FakeHost::new();
    let err = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect_err("PCI_Config field beyond region");
    let m = eval_err_msg(err);
    assert!(m.contains("region"), "got {m}");

    // Region claims 0x200 bytes; field at byte 0xFF spans 2 bytes -> beyond
    // the 256-byte PCI config space (rejected before the host read).
    let mut fields = field_entry_reserved(0xFF * 8);
    fields.extend(field_entry_named(b"VAL_", 16));
    let extra = {
        let mut e = op_region(b"CFG_", 2, &int_const(0), &int_const(0x200));
        e.extend(field_op(b"CFG_", &fields));
        e
    };
    let table = root_device_table(&extra, &method_body);
    let mut host = FakeHost::new();
    let err = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect_err("PCI_Config offset beyond 256 bytes");
    let m = eval_err_msg(err);
    assert!(m.contains("pci config"), "got {m}");
}

#[test]
fn pci_config_adr_method_and_name_are_resolved_and_fail_closed() {
    let extra = {
        let mut e = method_op(b"_ADR", 0, &return_expr(&dword_const(0x0002_0003)));
        e.extend(op_region(b"CFG_", 2, &int_const(0), &int_const(0x20)));
        e.extend(field_op(b"CFG_", &field_entry_named(b"VAL_", 8)));
        e
    };
    let method_body = if_eq_return(b"VAL_", &int_const(0x5a), &good_buffer(), &bad_buffer());
    let table = root_device_table(&extra, &method_body);

    // FakeHost expects 00:02.3: success proves the Method(_ADR) value was
    // evaluated and passed to read_pci_config.
    let mut host = FakeHost::with_bdf((0, 2, 3));
    host.write_cfg(0, &[0x5a]);
    let eval = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect("ADR method routed to 00:02.3");
    assert_eq!(high_memory_window(&eval.resources).unwrap().start, GOOD_BASE);

    // Wrong host BDF -> read fails; evaluator must not fall back to 00:00.0.
    let mut host = FakeHost::with_bdf((0, 0, 0));
    host.write_cfg(0, &[0x5a]);
    assert!(evaluate_root_crs(&[table.as_slice()], 0, &mut host, None).is_err());

    // Name(_ADR, ...) form.
    let extra = {
        let mut e = name_op(b"_ADR", &dword_const(0x0002_0003));
        e.extend(op_region(b"CFG_", 2, &int_const(0), &int_const(0x20)));
        e.extend(field_op(b"CFG_", &field_entry_named(b"VAL_", 8)));
        e
    };
    let table = root_device_table(&extra, &method_body);
    let mut host = FakeHost::with_bdf((0, 2, 3));
    host.write_cfg(0, &[0x5a]);
    let eval = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect("Name(_ADR) routed");
    assert_eq!(high_memory_window(&eval.resources).unwrap().start, GOOD_BASE);

    // Broken _ADR (non-integer Name) fails closed even for 00:00.0 host.
    let extra = {
        let mut e = name_op(b"_ADR", &[0x0D, b'x', 0x00]); // StringOp "x"
        e.extend(op_region(b"CFG_", 2, &int_const(0), &int_const(0x20)));
        e.extend(field_op(b"CFG_", &field_entry_named(b"VAL_", 8)));
        e
    };
    let table = root_device_table(&extra, &method_body);
    let mut host = FakeHost::new();
    host.write_cfg(0, &[0x5a]);
    assert!(evaluate_root_crs(&[table.as_slice()], 0, &mut host, None).is_err());
}

#[test]
fn pci_config_root_without_adr_defaults_to_00_00_0() {
    let extra = {
        let mut e = op_region(b"CFG_", 2, &int_const(0), &int_const(0x20));
        e.extend(field_op(b"CFG_", &field_entry_named(b"VAL_", 8)));
        e
    };
    let method_body = if_eq_return(b"VAL_", &int_const(0x5a), &good_buffer(), &bad_buffer());
    let table = root_device_table(&extra, &method_body);
    let mut host = FakeHost::new(); // bdf 00:00.0
    host.write_cfg(0, &[0x5a]);
    let eval = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect("root bridge without _ADR defaults to 00:00.0");
    assert_eq!(high_memory_window(&eval.resources).unwrap().start, GOOD_BASE);
}

#[test]
fn caret_parent_prefix_is_resolved_for_methods_and_names() {
    // Scope(\_SB) { Device(PCI0) { Name(_HID,...);
    //   Name(^TMPL, Buffer(good));
    //   Method(^ROOT, 0) { Return(TMPL) }
    //   Method(_CRS, 0) { Return(^ROOT()) } } }
    // Both the definition paths (`^ROOT`, `^TMPL`) and the `^ROOT` call
    // resolve one scope up to \_SB; ROOT's body scope is \_SB (parent of
    // its resolved path), where relative TMPL finds \_SB.TMPL.
    let mut dev = root_hid();
    dev.extend(name_op(
        &[0x5E, b'T', b'M', b'P', b'L'],
        &buffer_op(&good_template()),
    ));
    dev.extend(method_op(
        &[0x5E, b'R', b'O', b'O', b'T'],
        0,
        &return_expr(b"TMPL"),
    ));
    dev.extend(method_op(
        b"_CRS",
        0,
        &return_expr(&[0x5E, b'R', b'O', b'O', b'T']),
    ));
    let table = table(&scope_op(b"_SB_", &device_op(b"PCI0", &dev)));
    let mut host = FakeHost::new();
    let eval = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect("parent-prefixed method/name paths");
    assert_eq!(eval.root_path, vec!["_SB_", "PCI0"]);
    assert_eq!(high_memory_window(&eval.resources).unwrap().start, GOOD_BASE);
}

#[test]
fn failed_root_does_not_leak_globals_into_next_root() {
    // Root A stores 0xaa into \_SB_.MARK then fails (returns an Integer).
    // Root B succeeds only if MARK still evaluates to its definition 0x11;
    // without per-root reset the cached 0xaa would leak across candidates.
    let mark_def = name_op(b"MARK", &int_const(0x11));
    let mut a_body = Vec::new();
    // Store(ByteConst 0xaa, MARK): 70 0A AA "MARK"
    a_body.extend_from_slice(&[0x70, 0x0A, 0xaa, b'M', b'A', b'R', b'K']);
    a_body.extend(return_expr(&int_const(0x02))); // non-buffer -> root A fails

    let b_body = if_eq_return(
        b"MARK",
        &int_const(0x11),
        &good_buffer(),
        &int_const(0x03),
    );
    let mut roots = mark_def;
    let mut a = root_hid();
    a.extend(method_op(b"_CRS", 0, &a_body));
    roots.extend(device_op(b"A000", &a));
    let mut b = root_hid();
    b.extend(method_op(b"_CRS", 0, &b_body));
    roots.extend(device_op(b"B000", &b));
    let table = table(&scope_op(b"_SB_", &roots));
    let mut host = FakeHost::new();
    let eval = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect("root B must evaluate with clean globals");
    assert_eq!(eval.root_path, vec!["_SB_", "B000"]);
    assert_eq!(high_memory_window(&eval.resources).unwrap().start, GOOD_BASE);
}

#[test]
fn multiple_covering_roots_are_rejected_as_ambiguous() {
    let mut sb = Vec::new();
    for dev in [&b"A000"[..], &b"B000"[..]] {
        let mut d = root_hid();
        d.extend(name_op(b"_CRS", &buffer_op(&good_template())));
        sb.extend(device_op(dev, &d));
    }
    let table = table(&scope_op(b"_SB_", &sb));
    let mut host = FakeHost::new();
    let err = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect_err("two covering roots are ambiguous");
    match err {
        CrsError::Eval(m) => assert!(m.contains("ambiguous"), "got {m}"),
        other => panic!("unexpected error {other:?}"),
    }
}

#[test]
fn bus_descriptor_must_cover_target_and_disambiguates_roots() {
    let tpl_bus = |min: u16, len: u16| {
        template_with(&[
            qword_desc(GOOD_BASE, HIGH_LEN, true),
            bus_desc(min, len),
        ])
    };
    let one = static_crs_table(true, &tpl_bus(0, 8));
    let mut host = FakeHost::new();
    assert!(evaluate_root_crs(&[one.as_slice()], 0x10, &mut host, None).is_err());
    assert!(evaluate_root_crs(&[one.as_slice()], 5, &mut host, None).is_ok());

    // Two roots with disjoint bus ranges: only the covering one is selected.
    let mut sb = Vec::new();
    let mut a = root_hid();
    a.extend(name_op(b"_CRS", &buffer_op(&tpl_bus(0, 8))));
    sb.extend(device_op(b"A000", &a));
    let mut b = root_hid();
    b.extend(name_op(b"_CRS", &buffer_op(&tpl_bus(8, 8))));
    sb.extend(device_op(b"B000", &b));
    let two = table(&scope_op(b"_SB_", &sb));
    let eval = evaluate_root_crs(&[two.as_slice()], 9, &mut host, None)
        .expect("root B covers bus 9");
    assert_eq!(eval.root_path, vec!["_SB_", "B000"]);
    let eval = evaluate_root_crs(&[two.as_slice()], 4, &mut host, None)
        .expect("root A covers bus 4");
    assert_eq!(eval.root_path, vec!["_SB_", "A000"]);
}

#[test]
fn root_bridge_segment_filters_same_bus_multi_segment_roots() {
    let tpl = template_with(&[qword_desc(GOOD_BASE, HIGH_LEN, true), bus_desc(0, 0x100)]);
    let mut sb = Vec::new();
    for (dev, seg) in [(&b"A000"[..], 0u64), (&b"B000"[..], 1u64)] {
        let mut d = root_hid();
        d.extend(name_op(b"_SEG", &int_const(seg)));
        d.extend(name_op(b"_CRS", &buffer_op(&tpl)));
        sb.extend(device_op(dev, &d));
    }
    let table = table(&scope_op(b"_SB_", &sb));
    let mut host = FakeHost::new();
    let e1 = evaluate_root_crs_seg(&[table.as_slice()], 1, 5, &mut host, None)
        .expect("segment 1 root");
    assert_eq!(e1.root_path, vec!["_SB_", "B000"]);
    let e0 = evaluate_root_crs_seg(&[table.as_slice()], 0, 5, &mut host, None)
        .expect("segment 0 root");
    assert_eq!(e0.root_path, vec!["_SB_", "A000"]);
    // The segment-0 wrapper must not report the two segments' legally
    // reused bus numbers as an ambiguous root.
    let e = evaluate_root_crs(&[table.as_slice()], 5, &mut host, None).expect("seg0 wrapper");
    assert_eq!(e.root_path, vec!["_SB_", "A000"]);
}

#[test]
fn root_bridge_method_hid_is_recognized() {
    let mut body = method_op(b"_HID", 0, &return_expr(&dword_const(0x080A_D041)));
    body.extend(name_op(b"_CRS", &buffer_op(&good_template())));
    let table = table(&scope_op(b"_SB_", &device_op(b"PCI0", &body)));
    let mut host = FakeHost::new();
    let eval = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect("Method(_HID) root bridge");
    assert_eq!(eval.root_path, vec!["_SB_", "PCI0"]);
    assert_eq!(
        high_memory_window(&eval.resources).unwrap().start,
        GOOD_BASE
    );
}

#[test]
fn duplicate_and_ambiguous_namespace_definitions_are_rejected() {
    // Duplicate Name references must error, not silently pick the first.
    let mut extra = name_op(b"FOO_", &int_const(1));
    extra.extend(name_op(b"FOO_", &int_const(2)));
    let method_body = return_expr(b"FOO_");
    let table = root_device_table(&extra, &method_body);
    let mut host = FakeHost::new();
    let err = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect_err("duplicate Name definition must be rejected");
    let m = eval_err_msg(err);
    assert!(m.contains("duplicate") || m.contains("ambiguous"), "got {m}");

    // Duplicate _CRS methods (same namespace path).
    let mut extra = method_op(b"_CRS", 0, &return_expr(&good_buffer()));
    extra.extend(method_op(b"_CRS", 0, &return_expr(&bad_buffer())));
    let table = root_device_table(&extra, &[]);
    let mut host = FakeHost::new();
    let err = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect_err("duplicate _CRS method must be rejected");
    let m = eval_err_msg(err);
    assert!(m.contains("duplicate") || m.contains("ambiguous"), "got {m}");

    // Cross-kind ambiguity: Name and Method with the same path.
    let mut extra = name_op(b"FOO_", &int_const(1));
    extra.extend(method_op(b"FOO_", 0, &return_expr(&int_const(2))));
    let table = root_device_table(&extra, &method_body);
    let mut host = FakeHost::new();
    let err = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect_err("cross-kind namespace ambiguity must be rejected");
    let m = eval_err_msg(err);
    assert!(m.contains("duplicate") || m.contains("ambiguous"), "got {m}");
}

#[test]
fn wide_fields_do_not_reject_the_field_list_and_fail_only_when_used() {
    // WIDE is 128 bits (>64), VAL is 16 bits at bit 128, region is 32B.
    let mut fields = field_entry_named(b"WIDE", 128);
    fields.extend(field_entry_named(b"VAL_", 16));
    let extra = {
        let mut e = op_region(b"REG_", 0, &int_const(0x6000), &int_const(0x20));
        e.extend(field_op(b"REG_", &fields));
        e
    };

    // Referencing only VAL works (field list not rejected by WIDE).
    let method_body = if_eq_return(b"VAL_", &int_const(0x4321), &good_buffer(), &bad_buffer());
    let table = root_device_table(&extra, &method_body);
    let mut host = FakeHost::new();
    host.write_mem(0x6010, &0x4321u16.to_le_bytes()); // bit 128 = byte 16
    let eval = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect("narrow field after wide field must remain readable");
    assert_eq!(high_memory_window(&eval.resources).unwrap().start, GOOD_BASE);

    // Referencing the wide field gives a clear unsupported-width error.
    let mut method_body = store_expr(b"WIDE", 0x60);
    method_body.extend(return_expr(&good_buffer()));
    let table = root_device_table(&extra, &method_body);
    let err = evaluate_root_crs(&[table.as_slice()], 0, &mut host, None)
        .expect_err("wide field reference must fail supported-width check");
    let m = eval_err_msg(err);
    assert!(m.contains("wider than 64"), "got {m}");
}

// ---------------------------------------------------------------------------
// Strict high-window / memory-map / static-confidence tests
// ---------------------------------------------------------------------------

fn res_qword(base: u64, len: u64, prefetch: bool, max_delta: u64) -> Resource {
    let end = base.checked_add(len.saturating_sub(1)).unwrap_or(u64::MAX);
    let max = end.saturating_add(max_delta);
    Resource {
        tag: 0x8A,
        res_type: ResType::Memory,
        mem: if prefetch {
            MemKind::Prefetch
        } else {
            MemKind::NonPrefetch
        },
        base,
        len,
        max,
        gran: 0,
        prefetch,
        bits64: true,
    }
}

#[test]
fn high_memory_window_accepts_nonprefetch_as_medium_and_checks_shape() {
    let good_win = Window::from_start_len(GOOD_BASE, HIGH_LEN).unwrap();
    let good = res_qword(GOOD_BASE, HIGH_LEN, true, 0);
    assert_eq!(
        validated_high_memory_window(&[good.clone()]),
        Ok(Some(ValidatedHighWindow {
            window: good_win,
            prefetchable: true,
        }))
    );
    assert_eq!(high_memory_window(&[good.clone()]), Some(good_win));

    // Non-prefetchable QWord is accepted as a Medium-confidence candidate
    // (prefetchable=false), not rejected.
    let nonpref = res_qword(GOOD_BASE, HIGH_LEN, false, 0);
    assert_eq!(
        validated_high_memory_window(&[nonpref.clone()]),
        Ok(Some(ValidatedHighWindow {
            window: good_win,
            prefetchable: false,
        }))
    );
    assert_eq!(high_memory_window(&[nonpref]), Some(good_win));

    // Prefetchable is preferred when both classes exist.
    let both = [
        res_qword(GOOD_BASE, HIGH_LEN, false, 0),
        res_qword(GOOD_BASE, HIGH_LEN, true, 0),
    ];
    assert_eq!(
        validated_high_memory_window(&both),
        Ok(Some(ValidatedHighWindow {
            window: good_win,
            prefetchable: true,
        }))
    );

    // A larger AddrRangeMax is valid for a variable-size descriptor
    // (ACPI 6.4 Table 6.44) and must not be rejected.
    let wider_max = res_qword(GOOD_BASE, HIGH_LEN, true, 1);
    assert_eq!(
        validated_high_memory_window(&[wider_max]),
        Ok(Some(ValidatedHighWindow {
            window: good_win,
            prefetchable: true,
        }))
    );
    // A below-4G QWord descriptor is irrelevant to the high-window
    // selection and must not poison it (prefetchable or not). A template
    // containing only low QWord windows yields Ok(None), not an error.
    let low_qword = res_qword(0x2000_0000, 0x1000_0000, true, 0);
    let good_low = res_qword(GOOD_BASE, HIGH_LEN, true, 0);
    assert_eq!(
        validated_high_memory_window(&[low_qword.clone(), good_low]),
        Ok(Some(ValidatedHighWindow {
            window: good_win,
            prefetchable: true,
        }))
    );
    assert_eq!(validated_high_memory_window(&[low_qword]), Ok(None));
    // A zero-length QWord entry is not a high-window candidate (disabled/
    // unused descriptor) and must not poison valid entries.
    let zero_len = res_qword(GOOD_BASE, 0, true, 0);
    assert_eq!(validated_high_memory_window(&[zero_len]), Ok(None));
    // Zero base spanning 4G / overflow / max below the length window /
    // alignment / malformed high descriptor are rejected.
    let mut short_max = res_qword(GOOD_BASE, HIGH_LEN, true, 0);
    short_max.max -= 1;
    for bad in [
        res_qword(0, HIGH_LEN, true, 0),
        res_qword(u64::MAX - 0x1000, 0x2000, true, 0),
        short_max,
        res_qword(GOOD_BASE + 0x10, HIGH_LEN, true, 0),
        res_qword(GOOD_BASE, HIGH_LEN + 0x10, true, 0),
    ] {
        assert!(
            validated_high_memory_window(&[bad.clone()]).is_err(),
            "expected rejection: {bad:?}"
        );
        assert!(high_memory_window(&[bad]).is_none());
    }

    // One malformed candidate among multiple poisons the result (fail-closed).
    let good2 = res_qword(GOOD_BASE, HIGH_LEN, true, 0);
    let mut bad2 = res_qword(BAD_BASE, HIGH_LEN, true, 0);
    bad2.max -= 1;
    assert!(validated_high_memory_window(&[good2, bad2]).is_err());
}

#[test]
fn trusted_pool_validation_rejects_ram_overlap_and_misalignment() {
    let w = Window::from_start_len(GOOD_BASE, HIGH_LEN).unwrap();
    // Empty map / disjoint RAM ranges are acceptable.
    assert!(validate_trusted_pool(w, &[], 1 << 20).is_ok());
    assert!(validate_trusted_pool(w, &[(0, 0x10_0000_0000)], 1 << 20).is_ok());
    // RAM overlap (half-open range touching/inside the window) is rejected.
    assert!(validate_trusted_pool(
        w,
        &[(GOOD_BASE - 0x1000, GOOD_BASE + 0x1000)],
        1 << 20
    )
    .is_err());
    assert!(window_overlaps_ranges(
        w,
        &[(GOOD_BASE - 0x1000, GOOD_BASE + 0x1000)]
    ));
    // Half-open range ending exactly at window start does NOT overlap.
    assert!(!window_overlaps_ranges(w, &[(0, GOOD_BASE)]));
    // Misaligned base or length for 1 MiB trust granularity is rejected.
    let unaligned = Window::from_start_len(GOOD_BASE + 0x1000, HIGH_LEN).unwrap();
    assert!(validate_trusted_pool(unaligned, &[], 1 << 20).is_err());
    let short = Window::from_start_len(GOOD_BASE, HIGH_LEN + 0x1000).unwrap();
    assert!(validate_trusted_pool(short, &[], 1 << 20).is_err());

    // Host SystemMemory read gating: only covered ranges pass; holes fail.
    let mapped = [(0x1000u64, 0x2000u64), (0x2000, 0x3000)];
    assert!(range_is_covered(&mapped, 0x1800, 0x2800));
    assert!(!range_is_covered(&mapped, 0x1800, 0x3800));
    assert!(!range_is_covered(
        &[(0x1000, 0x2000), (0x3000, 0x4000)],
        0x1800,
        0x3800
    ));
}

#[test]
fn static_crs_fallback_is_capped_at_medium() {
    let template = template_with(&[qword_desc(0x40_0000_0000, 0x20_0000_0000, true)]);
    let table = static_crs_table(true, &template);
    let f = reswin::best_static_crs(&table, Some(0)).expect("static _CRS candidate");
    assert_eq!(f.confidence, Confidence::Medium);
    assert!(f.confidence < Confidence::High);
}
