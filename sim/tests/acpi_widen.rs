//! Host-side tests for the Stage C ACPI `_CRS` widening core
//! (`loader/src/acpi_widen_core.rs`) and the `acpi_crs_core` evaluator
//! extension (`ConcatenateResTemplate`, opcode 0x84).
//!
//! Pure core tests only: no UEFI and no hardware writes. The generated
//! SSDT is evaluated end-to-end through `acpi_crs_core` against synthetic
//! DSDTs (Name shape, Method shape, in-place empty descriptor fill and
//! ConcatenateResTemplate append), plus the archived Z170-A DSDT/SSDT-01
//! gold scan.

extern crate alloc;

#[path = "../../loader/src/acpi_scan_core.rs"]
#[allow(dead_code, unused_imports)]
mod acpi_scan_core;
#[path = "../../loader/src/acpi_crs_core.rs"]
#[allow(dead_code)]
mod acpi_crs_core;
#[path = "../../loader/src/acpi_widen_core.rs"]
#[allow(dead_code)]
mod acpi_widen_core;

use acpi_crs_core::{evaluate_root_crs, CrsHost};
use acpi_widen_core::*;
use reswin::desc::{parse_template_checked, MemKind, ResType};

// ---------------------------------------------------------------------------
// Minimal AML builders (test-side fixtures)
// ---------------------------------------------------------------------------

fn pkg_len(content_len: usize) -> Vec<u8> {
    for k in 1..=4usize {
        let total = content_len + k;
        let limit = match k {
            1 => 63usize,
            2 => (1usize << 12) - 1,
            3 => (1usize << 20) - 1,
            _ => (1usize << 28) - 1,
        };
        if total <= limit {
            let mut out = Vec::new();
            if k == 1 {
                out.push((total as u8) & 0x3F);
            } else {
                out.push((((k - 1) as u8) << 6) | (total & 0x0F) as u8);
                for i in 1..k {
                    out.push(((total >> (4 + 8 * (i - 1))) & 0xFF) as u8);
                }
            }
            return out;
        }
    }
    panic!("content too large");
}

fn wrap(op: &[u8], content: &[u8]) -> Vec<u8> {
    let mut o = op.to_vec();
    o.extend_from_slice(&pkg_len(content.len()));
    o.extend_from_slice(content);
    o
}

fn int_bytes(v: u64) -> Vec<u8> {
    if v == 0 {
        vec![0x00]
    } else if v == 1 {
        vec![0x01]
    } else if v <= 0xFF {
        vec![0x0A, v as u8]
    } else if v <= 0xFFFF {
        let mut o = vec![0x0B];
        o.extend_from_slice(&(v as u16).to_le_bytes());
        o
    } else if v <= 0xFFFF_FFFF {
        let mut o = vec![0x0C];
        o.extend_from_slice(&(v as u32).to_le_bytes());
        o
    } else {
        let mut o = vec![0x0E];
        o.extend_from_slice(&v.to_le_bytes());
        o
    }
}

fn name_op(seg: &[u8; 4], value: &[u8]) -> Vec<u8> {
    let mut o = vec![0x08];
    o.extend_from_slice(seg);
    o.extend_from_slice(value);
    o
}

fn namestring(segs: &[&[u8; 4]]) -> Vec<u8> {
    let mut o = vec![b'\\'];
    match segs.len() {
        1 => {}
        2 => o.push(0x2E),
        n => {
            o.push(0x2F);
            o.push(n as u8);
        }
    }
    for s in segs {
        o.extend_from_slice(*s);
    }
    o
}

fn scope_op(segs: &[&[u8; 4]], body: &[u8]) -> Vec<u8> {
    let mut content = namestring(segs);
    content.extend_from_slice(body);
    wrap(&[0x10], &content)
}

fn device_op(seg: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut content = seg.to_vec();
    content.extend_from_slice(body);
    wrap(&[0x5B, 0x82], &content)
}

fn method_op(seg: &[u8; 4], flags: u8, body: &[u8]) -> Vec<u8> {
    let mut content = seg.to_vec();
    content.push(flags);
    content.extend_from_slice(body);
    wrap(&[0x14], &content)
}

fn buffer_op(bytes: &[u8]) -> Vec<u8> {
    let mut content = int_bytes(bytes.len() as u64);
    content.extend_from_slice(bytes);
    wrap(&[0x11], &content)
}

fn return_op(expr: &[u8]) -> Vec<u8> {
    let mut o = vec![0xA4];
    o.extend_from_slice(expr);
    o
}

fn acpi_table(sig: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut t = Vec::new();
    t.extend_from_slice(sig);
    t.extend_from_slice(&((36 + body.len()) as u32).to_le_bytes());
    t.push(2);
    t.push(0);
    t.extend_from_slice(b"TESTID");
    t.extend_from_slice(b"TESTTBL ");
    t.extend_from_slice(&1u32.to_le_bytes());
    t.extend_from_slice(b"TSIN");
    t.extend_from_slice(&1u32.to_le_bytes());
    assert_eq!(t.len(), 36);
    t.extend_from_slice(body);
    fix_checksum(&mut t);
    assert!(checksum_ok(&t));
    t
}

const PNP0A08: u32 = 0x080A_D041;
const PNP0A03: u32 = 0x030A_D041;

fn hid_name(eisa: u32) -> Vec<u8> {
    let mut v = vec![0x0C];
    v.extend_from_slice(&eisa.to_le_bytes());
    name_op(b"_HID", &v)
}

fn dword_mem_desc(base: u32, len: u32) -> Vec<u8> {
    let mut d = Vec::new();
    d.extend_from_slice(&[0x87, 0x17, 0x00]); // tag, len=23
    d.extend_from_slice(&[0x00, 0x0C, 0x01]); // memory, Producer/fixed, noncache RW
    d.extend_from_slice(&0u32.to_le_bytes()); // gran
    d.extend_from_slice(&base.to_le_bytes());
    d.extend_from_slice(&(base + len - 1).to_le_bytes());
    d.extend_from_slice(&0u32.to_le_bytes()); // trans
    d.extend_from_slice(&len.to_le_bytes());
    d
}

fn empty_qword_desc() -> Vec<u8> {
    let mut d = vec![0u8; 46];
    d[0] = 0x8A;
    d[1] = 0x2B;
    d[2] = 0x00;
    d[3] = 0x00; // memory
    d[4] = 0x0C; // producer, fixed
    d[5] = 0x01; // noncache rw
    d
}

fn resource_template(descs: &[Vec<u8>], end_checksum: u8) -> Vec<u8> {
    let mut t = Vec::new();
    for d in descs {
        t.extend_from_slice(d);
    }
    t.push(0x79);
    t.push(end_checksum);
    t
}

/// DSDT with a single PCI bus in Scope(\_SB), declared via Name(_CRS, Buffer).
fn dsdt_name_crs(template: &[u8]) -> Vec<u8> {
    let mut pci0 = Vec::new();
    pci0.extend_from_slice(&hid_name(PNP0A08));
    pci0.extend_from_slice(&name_op(b"_CRS", &buffer_op(template)));
    let body = scope_op(&[b"_SB_"], &device_op(b"PCI0", &pci0));
    acpi_table(b"DSDT", &body)
}

/// DSDT with a single PCI bus whose _CRS is a zero-arg Method returning
/// the template buffer.
fn dsdt_method_crs(template: &[u8]) -> Vec<u8> {
    let mut pci0 = Vec::new();
    pci0.extend_from_slice(&hid_name(PNP0A08));
    pci0.extend_from_slice(&method_op(
        b"_CRS",
        0x08,
        &return_op(&buffer_op(template)),
    ));
    let body = scope_op(&[b"_SB_"], &device_op(b"PCI0", &pci0));
    acpi_table(b"DSDT", &body)
}

struct EmptyHost;

impl CrsHost for EmptyHost {
    fn read_system_memory(&mut self, _addr: u64, _out: &mut [u8]) -> Result<(), ()> {
        Err(())
    }
    fn read_pci_config(
        &mut self,
        _bus: u8,
        _dev: u8,
        _fun: u8,
        _offset: u16,
        _out: &mut [u8],
    ) -> Result<(), ()> {
        Err(())
    }
}

fn renamed_dsdt(dsdt: &[u8], plan: &BusCrsPlan) -> Vec<u8> {
    let edit = rename_edit(plan);
    let mut copy = dsdt.to_vec();
    let orig = apply_rename(&mut copy, &edit).expect("apply rename");
    assert!(verify_renamed(&copy, &edit));
    // Restore to prove rollback path too.
    assert!(rollback_rename(&mut copy, &edit, orig));
    assert_eq!(copy, dsdt);
    apply_rename(&mut copy, &edit).expect("apply rename again");
    copy
}

// ---------------------------------------------------------------------------
// DSDT scan / rename validation
// ---------------------------------------------------------------------------

#[test]
fn scan_name_crs_finds_bus_and_rename_offset() {
    let tpl = resource_template(&[empty_qword_desc()], 0);
    let dsdt = dsdt_name_crs(&tpl);
    let plan = plan_bus_crs(&[&dsdt]).expect("plan");
    assert_eq!(&plan.bus_name, b"PCI0");
    assert_eq!(plan.dsdt_index, 0);
    assert!(!plan.old_is_method);
    assert_eq!(&dsdt[plan.rename_off..plan.rename_off + 4], b"_CRS");
    assert_eq!(plan.bus_path_string(), "\\_SB.PCI0");

    let edit = rename_edit(&plan);
    verify_dsdt_for_rename(&dsdt, &edit).expect("verify");
    let mut patched = dsdt.clone();
    let orig_ck = dsdt[ACPI_CKSUM_OFF];
    let got_ck = apply_rename(&mut patched, &edit).expect("apply");
    assert_eq!(got_ck, orig_ck);
    assert!(verify_renamed(&patched, &edit));
    assert_eq!(&patched[plan.rename_off..plan.rename_off + 4], b"WCRS");
    assert_ne!(patched[ACPI_CKSUM_OFF], orig_ck);
    assert!(checksum_ok(&patched));
    // Rollback restores the exact original bytes/checksum.
    assert!(rollback_rename(&mut patched, &edit, orig_ck));
    assert_eq!(patched, dsdt);
    assert!(checksum_ok(&patched));
}

#[test]
fn scan_method_crs_and_pnp0a03_variant() {
    let tpl = resource_template(&[dword_mem_desc(0xE000_0000, 0x1000_0000)], 0);
    let mut pci0 = Vec::new();
    pci0.extend_from_slice(&hid_name(PNP0A03));
    pci0.extend_from_slice(&method_op(b"_CRS", 0x08, &return_op(&buffer_op(&tpl))));
    // Use a Scope(\_SB.PCI0) form directly at top level.
    let body = scope_op(&[b"_SB_", b"PCI0"], &pci0);
    let dsdt = acpi_table(b"DSDT", &body);
    // Scope(\_SB.PCI0) with _HID inside is accepted as the bus block.
    let plan = plan_bus_crs(&[&dsdt]).expect("plan");
    assert_eq!(&plan.bus_name, b"PCI0");
    assert!(plan.old_is_method);
    assert_eq!(&dsdt[plan.rename_off..plan.rename_off + 4], b"_CRS");
}

#[test]
fn multi_bus_duplicate_and_unknown_shapes_refuse() {
    // Two PCI buses under \_SB.
    let tpl = resource_template(&[empty_qword_desc()], 0);
    let mut buses = Vec::new();
    for name in [b"PCI0", b"PCI1"] {
        let mut b = Vec::new();
        b.extend_from_slice(&hid_name(PNP0A08));
        b.extend_from_slice(&name_op(b"_CRS", &buffer_op(&tpl)));
        buses.extend_from_slice(&device_op(name, &b));
    }
    let dsdt = acpi_table(b"DSDT", &scope_op(&[b"_SB_"], &buses));
    assert_eq!(plan_bus_crs(&[&dsdt]), Err(WidenError::MultiplePciBuses));

    // No PCI bus at all.
    let other = acpi_table(
        b"DSDT",
        &scope_op(
            &[b"_SB_"],
            &device_op(b"FOO0", &name_op(b"_HID", &[0x0C, 0x41, 0xD0, 0x0C, 0x02])),
        ),
    );
    assert_eq!(plan_bus_crs(&[&other]), Err(WidenError::NoPciBus));

    // Duplicate _CRS (Name in Device + Method in a later Scope).
    let mut pci0 = Vec::new();
    pci0.extend_from_slice(&hid_name(PNP0A08));
    pci0.extend_from_slice(&name_op(b"_CRS", &buffer_op(&tpl)));
    let mut body = scope_op(&[b"_SB_"], &device_op(b"PCI0", &pci0));
    body.extend_from_slice(&scope_op(
        &[b"_SB_", b"PCI0"],
        &method_op(b"_CRS", 0x08, &return_op(&buffer_op(&tpl))),
    ));
    let dup = acpi_table(b"DSDT", &body);
    assert_eq!(plan_bus_crs(&[&dup]), Err(WidenError::DuplicateCrs));

    // Method _CRS with arguments (unknown shape).
    let mut pci0 = Vec::new();
    pci0.extend_from_slice(&hid_name(PNP0A08));
    pci0.extend_from_slice(&method_op(b"_CRS", 0x09, &return_op(&buffer_op(&tpl))));
    let bad_method = acpi_table(b"DSDT", &scope_op(&[b"_SB_"], &device_op(b"PCI0", &pci0)));
    assert_eq!(plan_bus_crs(&[&bad_method]), Err(WidenError::UnknownCrsShape));

    // Name _CRS whose value is not a Buffer.
    let mut pci0 = Vec::new();
    pci0.extend_from_slice(&hid_name(PNP0A08));
    pci0.extend_from_slice(&name_op(b"_CRS", &int_bytes(7)));
    let bad_name = acpi_table(b"DSDT", &scope_op(&[b"_SB_"], &device_op(b"PCI0", &pci0)));
    assert_eq!(plan_bus_crs(&[&bad_name]), Err(WidenError::UnknownCrsShape));

    // Missing _CRS on the bus.
    let mut pci0 = Vec::new();
    pci0.extend_from_slice(&hid_name(PNP0A08));
    let no_crs = acpi_table(b"DSDT", &scope_op(&[b"_SB_"], &device_op(b"PCI0", &pci0)));
    assert_eq!(plan_bus_crs(&[&no_crs]), Err(WidenError::NoCrs));
}

#[test]
fn crs_in_ssdt_only_and_private_name_conflict_refuse() {
    let tpl = resource_template(&[empty_qword_desc()], 0);
    let mut pci0 = Vec::new();
    pci0.extend_from_slice(&hid_name(PNP0A08));
    let dsdt = acpi_table(b"DSDT", &scope_op(&[b"_SB_"], &device_op(b"PCI0", &pci0)));
    let ssdt = acpi_table(
        b"SSDT",
        &scope_op(
            &[b"_SB_", b"PCI0"],
            &method_op(b"_CRS", 0x08, &return_op(&buffer_op(&tpl))),
        ),
    );
    assert_eq!(
        plan_bus_crs(&[&dsdt, &ssdt]),
        Err(WidenError::CrsNotInDsdt)
    );

    // Private-name collision in an SSDT (anywhere in the table bytes).
    let mut collision_body = Vec::new();
    collision_body.extend_from_slice(&name_op(b"_CRS", &buffer_op(&tpl)));
    collision_body.extend_from_slice(&name_op(b"WCRS", &int_bytes(0)));
    let mut pci0 = Vec::new();
    pci0.extend_from_slice(&hid_name(PNP0A08));
    pci0.extend_from_slice(&name_op(b"_CRS", &buffer_op(&tpl)));
    let dsdt2 = acpi_table(b"DSDT", &scope_op(&[b"_SB_"], &device_op(b"PCI0", &pci0)));
    let ssdt2 = acpi_table(b"SSDT", &scope_op(&[b"_SB_"], &collision_body));
    assert_eq!(
        plan_bus_crs(&[&dsdt2, &ssdt2]),
        Err(WidenError::PrivateNameConflict(*b"WCRS"))
    );
}

#[test]
fn malformed_tables_and_aml_refuse() {
    let tpl = resource_template(&[empty_qword_desc()], 0);
    let dsdt = dsdt_name_crs(&tpl);
    // Bad checksum.
    let mut bad = dsdt.clone();
    bad[ACPI_CKSUM_OFF] ^= 0x5A;
    assert!(matches!(
        plan_bus_crs(&[&bad]),
        Err(WidenError::BadChecksum(0))
    ));
    // Length mismatch.
    let mut short = dsdt.clone();
    short.pop();
    assert!(matches!(
        plan_bus_crs(&[&short]),
        Err(WidenError::TableLenMismatch(0))
    ));
    // Wrong signature.
    let mut wrong_sig = dsdt.clone();
    wrong_sig[..4].copy_from_slice(b"APIC");
    fix_checksum(&mut wrong_sig);
    assert_eq!(plan_bus_crs(&[&wrong_sig]), Err(WidenError::BadSignature(0)));
    // Unknown top-level opcode.
    let unknown = acpi_table(b"DSDT", &[0xF0, 0x01, 0x02]);
    assert!(matches!(
        plan_bus_crs(&[&unknown]),
        Err(WidenError::MalformedAml(_))
    ));
    // No tables / no DSDT.
    assert_eq!(plan_bus_crs(&[]), Err(WidenError::NoTables));
    let ssdt_only = acpi_table(b"SSDT", &scope_op(&[b"_SB_"], &[]));
    assert_eq!(plan_bus_crs(&[&ssdt_only]), Err(WidenError::NoDsdt));
    // Out-of-bounds/renamed DSDT checks.
    let plan = plan_bus_crs(&[&dsdt]).unwrap();
    let edit = rename_edit(&plan);
    let mut not_dsdt = dsdt.clone();
    not_dsdt[..4].copy_from_slice(b"SSDT");
    fix_checksum(&mut not_dsdt);
    assert!(verify_dsdt_for_rename(&not_dsdt, &edit).is_err());
}

#[test]
fn z170a_gold_dsdt_scans_and_renames() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    let dsdt = std::fs::read(format!(
        "{root}/docs/evidence/tu106-1f07-acpi-dump/dsdt.aml"
    ))
    .expect("dsdt.aml fixture");
    let ssdt = std::fs::read(format!(
        "{root}/docs/evidence/tu106-1f07-acpi-dump/ssdt-01.aml"
    ))
    .expect("ssdt-01.aml fixture");
    let plan = plan_bus_crs(&[dsdt.as_slice(), ssdt.as_slice()]).expect("Z170-A plan");
    assert_eq!(&plan.bus_name, b"PCI0");
    assert_eq!(plan.dsdt_index, 0);
    assert!(plan.old_is_method);
    assert_eq!(&dsdt[plan.rename_off..plan.rename_off + 4], b"_CRS");
    let edit = rename_edit(&plan);
    let mut patched = dsdt.clone();
    apply_rename(&mut patched, &edit).expect("apply");
    assert!(verify_renamed(&patched, &edit));
    assert!(checksum_ok(&patched));
    rollback_rename(&mut patched, &edit, dsdt[ACPI_CKSUM_OFF]);
    assert_eq!(patched, dsdt);
}

// ---------------------------------------------------------------------------
// SSDT bytes / descriptor / checksum
// ---------------------------------------------------------------------------

#[test]
fn qword_descriptor_layout_and_endtag_checksum() {
    let base = 0x20_0000_0000u64;
    let len = 0x10_0000_0000u64;
    let desc = qword_memory_descriptor(base, len).expect("descriptor");
    assert_eq!(desc.len(), 46);
    assert_eq!(&desc[..6], &[0x8A, 0x2B, 0x00, 0x00, 0x0C, 0x03]);
    assert_eq!(u64::from_le_bytes(desc[6..14].try_into().unwrap()), 0);
    assert_eq!(u64::from_le_bytes(desc[14..22].try_into().unwrap()), base);
    assert_eq!(
        u64::from_le_bytes(desc[22..30].try_into().unwrap()),
        base + len - 1
    );
    assert_eq!(u64::from_le_bytes(desc[30..38].try_into().unwrap()), 0);
    assert_eq!(u64::from_le_bytes(desc[38..46].try_into().unwrap()), len);

    let buf = window_resource_buffer(base, len).expect("buffer");
    assert_eq!(buf.len(), 48);
    assert_eq!(buf[46], 0x79);
    assert_eq!(acpi_sum(&buf), 0, "resource template EndTag checksum");
    let parsed = parse_template_checked(&buf);
    assert!(parsed.clean);
    assert_eq!(parsed.resources.len(), 1);
    let r = parsed.resources[0];
    assert_eq!(r.tag, 0x8A);
    assert_eq!(r.res_type, ResType::Memory);
    assert_eq!(r.mem, MemKind::NonPrefetch);
    assert!(r.bits64);
    assert_eq!(r.base, base);
    assert_eq!(r.len, len);
    assert_eq!(r.max, base + len - 1);

    assert!(qword_memory_descriptor(0, 0).is_err());
    assert!(qword_memory_descriptor(u64::MAX, 2).is_err());
}

#[test]
fn ssdt_header_checksum_and_aml_scope() {
    let ssdt = build_ssdt(*b"PCI0", 0x20_0000_0000, 0x10_0000_0000).expect("ssdt");
    assert_eq!(&ssdt[..4], b"SSDT");
    let declared = u32::from_le_bytes(ssdt[4..8].try_into().unwrap()) as usize;
    assert_eq!(declared, ssdt.len());
    assert_eq!(ssdt[8], 2);
    assert!(checksum_ok(&ssdt));
    assert_eq!(&ssdt[10..16], b"NVUEFI");
    assert_eq!(&ssdt[16..24], b"WIDENCRS");
    // AML body: ScopeOp with root dual-name \_SB_.PCI0, and names present.
    assert_eq!(ssdt[36], 0x10);
    let root_at = ssdt[37..45].iter().position(|&c| c == b'\\').unwrap() + 37;
    assert_eq!(
        &ssdt[root_at..root_at + 10],
        &[b'\\', 0x2E, b'_', b'S', b'B', b'_', b'P', b'C', b'I', b'0']
    );
    assert!(ssdt.windows(4).any(|w| w == b"WWIN"));
    assert!(ssdt.windows(4).any(|w| w == b"NVUU"));
    assert!(!ssdt.windows(4).any(|w| w == b"WCHK"));
    assert!(ssdt.windows(4).any(|w| w == b"_CRS"));
    // Tampering breaks the checksum.
    let mut bad = ssdt.clone();
    bad[50] ^= 1;
    assert!(!checksum_ok(&bad));

    // Input validation.
    assert!(matches!(
        build_ssdt(*b"PCI0", 0x1_0000_0000 - WINDOW_ALIGN, WINDOW_ALIGN),
        Err(WidenError::Window(WindowReason::NotAbove4G))
    ));
    assert!(matches!(
        build_ssdt(*b"PCI0", 0x20_0000_0000, 0x1000),
        Err(WidenError::Window(WindowReason::NotAligned))
    ));
    assert!(matches!(
        build_ssdt(*b"PCI0", 0x20_0000_0000, 0),
        Err(WidenError::Window(WindowReason::ZeroLength))
    ));
    assert!(build_ssdt(*b"1ABC", 0x20_0000_0000, 0x10_0000_0000).is_err());
}

#[test]
fn helper_name_is_nvuu_and_wchk_is_not_a_conflict() {
    let tpl = resource_template(&[dword_mem_desc(0xE000_0000, 0x1000_0000)], 0);
    let mut pci0 = Vec::new();
    pci0.extend_from_slice(&hid_name(PNP0A08));
    pci0.extend_from_slice(&name_op(b"_CRS", &buffer_op(&tpl)));
    // ASUS Notebook DSDTs contain WCHK (issue #694): no longer our helper.
    pci0.extend_from_slice(&name_op(b"WCHK", &int_bytes(0)));
    let dsdt = acpi_table(b"DSDT", &scope_op(&[b"_SB_"], &device_op(b"PCI0", &pci0)));
    let plan = plan_bus_crs(&[&dsdt]).expect("WCHK in OEM tables must not conflict");
    let patched = renamed_dsdt(&dsdt, &plan);
    let ssdt = build_ssdt(plan.bus_name, 0x20_0000_0000, 0x10_0000_0000).expect("ssdt");
    assert!(ssdt.windows(4).any(|w| w == b"NVUU"));
    assert!(!ssdt.windows(4).any(|w| w == b"WCHK"));

    // The generated _CRS calls the same helper name it declares.
    let mut host = EmptyHost;
    let eval = evaluate_root_crs(
        &[patched.as_slice(), ssdt.as_slice()],
        0,
        &mut host,
        Some(0x07DF),
    )
    .expect("evaluate widened _CRS with NVUU helper");
    assert!(eval.template_clean);
    assert_eq!(qword_resources(&eval.resources), vec![(0x20_0000_0000, 0x10_0000_0000)]);

    // A genuine NVUU collision still fails closed.
    let mut pci0 = Vec::new();
    pci0.extend_from_slice(&hid_name(PNP0A08));
    pci0.extend_from_slice(&name_op(b"_CRS", &buffer_op(&tpl)));
    pci0.extend_from_slice(&name_op(b"NVUU", &int_bytes(0)));
    let collided = acpi_table(b"DSDT", &scope_op(&[b"_SB_"], &device_op(b"PCI0", &pci0)));
    assert_eq!(
        plan_bus_crs(&[&collided]),
        Err(WidenError::PrivateNameConflict(*b"NVUU"))
    );
}

// ---------------------------------------------------------------------------
// Generated _CRS evaluation through acpi_crs_core
// ---------------------------------------------------------------------------

fn qword_resources(resources: &[reswin::desc::Resource]) -> Vec<(u64, u64)> {
    resources
        .iter()
        .filter(|r| r.is_memory() && r.bits64 && r.len > 0)
        .map(|r| (r.base, r.len))
        .collect()
}

#[test]
fn generated_crs_fills_existing_empty_qword_name_shape() {
    let low = dword_mem_desc(0xE000_0000, 0x1000_0000);
    let tpl = resource_template(&[low, empty_qword_desc()], 0);
    let dsdt = dsdt_name_crs(&tpl);
    let plan = plan_bus_crs(&[&dsdt]).unwrap();
    let patched_dsdt = renamed_dsdt(&dsdt, &plan);
    let ssdt = build_ssdt(plan.bus_name, 0x20_0000_0000, 0x10_0000_0000).unwrap();

    let mut host = EmptyHost;
    let eval = evaluate_root_crs(
        &[patched_dsdt.as_slice(), ssdt.as_slice()],
        0,
        &mut host,
        Some(0x07DF),
    )
    .expect("evaluate widened _CRS");
    assert!(eval.template_clean);
    assert_eq!(eval.root_path, vec!["_SB_", "PCI0"]);
    let q = qword_resources(&eval.resources);
    assert_eq!(q, vec![(0x20_0000_0000, 0x10_0000_0000)]);
    // Original low DWordMemory descriptor still present.
    assert!(eval
        .resources
        .iter()
        .any(|r| r.tag == 0x87 && r.base == 0xE000_0000 && r.len == 0x1000_0000));
}

#[test]
fn generated_crs_concatenates_when_no_empty_qword_method_shape() {
    let low = dword_mem_desc(0xE000_0000, 0x1000_0000);
    let tpl = resource_template(&[low], 0);
    let dsdt = dsdt_method_crs(&tpl);
    let plan = plan_bus_crs(&[&dsdt]).unwrap();
    assert!(plan.old_is_method);
    let patched_dsdt = renamed_dsdt(&dsdt, &plan);
    let ssdt = build_ssdt(plan.bus_name, 0x20_0000_0000, 0x10_0000_0000).unwrap();

    let mut host = EmptyHost;
    let eval = evaluate_root_crs(
        &[patched_dsdt.as_slice(), ssdt.as_slice()],
        0,
        &mut host,
        Some(0x07DF),
    )
    .expect("evaluate widened _CRS (concat)");
    assert!(eval.template_clean);
    let q = qword_resources(&eval.resources);
    assert_eq!(q, vec![(0x20_0000_0000, 0x10_0000_0000)]);
    assert!(eval
        .resources
        .iter()
        .any(|r| r.tag == 0x87 && r.base == 0xE000_0000 && r.len == 0x1000_0000));
}

#[test]
fn generated_crs_replaces_existing_high_qword_and_preserves_low_qword() {
    // Low non-empty QWordMemory (below 4G): condition false -> remains and
    // a second high descriptor is concatenated.
    let low_qword = {
        let mut d = qword_memory_descriptor(0x1_0000_0000 - 0x1000_0000, 0x1000_0000).unwrap();
        // force min below 4G so high-dword check is zero
        d[14..22].copy_from_slice(&0x1000_0000u64.to_le_bytes());
        d[22..30].copy_from_slice(&0x1FFF_FFFFu64.to_le_bytes());
        d.to_vec()
    };
    let tpl_low = resource_template(&[low_qword.clone()], 0);
    let dsdt_low = dsdt_name_crs(&tpl_low);
    let plan = plan_bus_crs(&[&dsdt_low]).unwrap();
    let patched = renamed_dsdt(&dsdt_low, &plan);
    let ssdt = build_ssdt(plan.bus_name, 0x20_0000_0000, 0x10_0000_0000).unwrap();
    let mut host = EmptyHost;
    let eval = evaluate_root_crs(
        &[patched.as_slice(), ssdt.as_slice()],
        0,
        &mut host,
        Some(0x07DF),
    )
    .expect("evaluate low qword + concat");
    let q = qword_resources(&eval.resources);
    assert!(q.contains(&(0x1000_0000, 0x1000_0000)));
    assert!(q.contains(&(0x20_0000_0000, 0x10_0000_0000)));
    assert_eq!(q.len(), 2);

    // Existing high non-empty QWord (min >= 4G): condition true -> replaced
    // in place, so the old high window is gone and only the new one remains.
    let old_high = qword_memory_descriptor(0x10_0000_0000, 0x1_0000_0000)
        .unwrap()
        .to_vec();
    let tpl_high = resource_template(&[old_high], 0);
    let dsdt_high = dsdt_name_crs(&tpl_high);
    let plan = plan_bus_crs(&[&dsdt_high]).unwrap();
    let patched = renamed_dsdt(&dsdt_high, &plan);
    let ssdt = build_ssdt(plan.bus_name, 0x20_0000_0000, 0x10_0000_0000).unwrap();
    let eval = evaluate_root_crs(
        &[patched.as_slice(), ssdt.as_slice()],
        0,
        &mut host,
        Some(0x07DF),
    )
    .expect("evaluate high qword replace");
    let q = qword_resources(&eval.resources);
    assert_eq!(q, vec![(0x20_0000_0000, 0x10_0000_0000)]);
}

// ---------------------------------------------------------------------------
// Window / route / MTRR planning matrix
// ---------------------------------------------------------------------------

fn intel_facts() -> RouteFacts {
    RouteFacts {
        vendor: CpuRouteVendor::Intel,
        physical_bits: 46,
        mobile: false,
        memory_end: 0x1_0000_0000,
        occupied: vec![(0x30_0000_0000, 0x31_0000_0000)],
        intel_host_bridge: true,
        intel_touud: Some(0x1_0000_0000),
        amd_top_mem2: None,
        amd_anchor: None,
        amd_fabric: None,
        existing_high_window: None,
    }
}

fn ok_mtrr_plain() -> Vec<u8> {
    vec![0, 1, 0, 1, 0]
}

#[test]
fn window_planner_intel_accepts_and_refuses_matrix() {
    let facts = intel_facts();
    let base = 0x20_0000_0000u64;
    let len = 0x10_0000_0000u64; // 64 GiB
    let plan = plan_window(base, len, &facts, &ok_mtrr_plain(), Some(true)).expect("plan");
    assert_eq!(plan.route, RouteKind::IntelTouud);
    assert_eq!(plan.mtrr, MtrrPlan::UncachedOrWc);
    assert_eq!(plan.floor, 0x1_0000_0000);
    assert_eq!(plan.ceiling, (1u64 << 46) - 1);

    // Shape checks.
    assert!(matches!(
        plan_window(base, 0, &facts, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::ZeroLength))
    ));
    assert!(matches!(
        plan_window(0xC000_0000, 0x1_0000_0000, &facts, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::NotAbove4G))
    ));
    assert!(matches!(
        plan_window(base + 0x1000, len, &facts, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::NotAligned))
    ));
    assert!(matches!(
        plan_window(base, 0x1000, &facts, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::NotAligned))
    ));
    assert!(matches!(
        plan_window(base, 0x10_1000, &facts, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::NotAligned))
    ));

    // Floor from memory_end / TOUUD.
    let mut f_floor = facts.clone();
    f_floor.memory_end = 0x2_8000_0000;
    assert!(matches!(
        plan_window(0x2_0000_0000, 0x1_0000_0000, &f_floor, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::BelowMemoryEnd { floor: 0x2_8000_0000 }))
    ));
    let mut f2 = facts.clone();
    f2.memory_end = 0x4_0000_0000;
    f2.intel_touud = Some(0x5_0000_0000);
    let p = plan_window(0x6_0000_0000, 0x1_0000_0000, &f2, &ok_mtrr_plain(), Some(true))
        .expect("touud floor");
    assert_eq!(p.floor, 0x5_0000_0000);
    assert!(matches!(
        plan_window(0x4_0000_0000, 0x1_0000_0000, &f2, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::BelowMemoryEnd { .. }))
    ));
    // Implausible TOUUD (far above memory map).
    let mut f3 = facts.clone();
    f3.memory_end = 0x1_0000_0000;
    f3.intel_touud = Some(0x7F_FFF0_0000);
    assert!(matches!(
        plan_window(base, len, &f3, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::IntelTouudImplausible))
    ));
    // Non-zero TOUUD below 4 GiB is not a real value for the register.
    let mut f_low = facts.clone();
    f_low.intel_touud = Some(0x1000_0000);
    assert!(matches!(
        plan_window(base, len, &f_low, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::IntelTouudImplausible))
    ));
    // Unprogrammed TOUUD with memory above 4G refused; with <=4G accepted.
    let mut f4 = facts.clone();
    f4.memory_end = 0x2_0000_0000;
    f4.intel_touud = Some(0);
    assert!(matches!(
        plan_window(base, len, &f4, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::IntelTouudImplausible))
    ));
    let mut f5 = facts.clone();
    f5.memory_end = 0x1_0000_0000;
    f5.intel_touud = Some(0);
    assert!(plan_window(base, len, &f5, &ok_mtrr_plain(), Some(true)).is_ok());

    // Physical ceiling.
    let mut f6 = facts.clone();
    f6.physical_bits = 36; // ceiling 64 GiB - 1
    assert!(matches!(
        plan_window(base, len, &f6, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::AbovePhysicalLimit { .. }))
    ));
    let mut f7 = facts.clone();
    f7.physical_bits = 7;
    assert!(matches!(
        plan_window(base, len, &f7, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::InvalidPhysicalBits))
    ));

    // Mobile / vendor / host bridge / TOUUD unreadable.
    let mut f8 = facts.clone();
    f8.mobile = true;
    assert!(matches!(
        plan_window(base, len, &f8, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::Mobile))
    ));
    let mut f9 = facts.clone();
    f9.vendor = CpuRouteVendor::Other;
    assert!(matches!(
        plan_window(base, len, &f9, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::UnsupportedCpu))
    ));
    let mut f10 = facts.clone();
    f10.intel_host_bridge = false;
    assert!(matches!(
        plan_window(base, len, &f10, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::NoIntelHostBridge))
    ));
    let mut f11 = facts.clone();
    f11.intel_touud = None;
    assert!(matches!(
        plan_window(base, len, &f11, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::IntelTouudUnreadable))
    ));

    // Occupied overlap (half-open).
    assert!(matches!(
        plan_window(0x30_0000_0000, 0x2_0000_0000, &facts, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::OverlapsOccupied { .. }))
    ));
    let mut f12 = facts.clone();
    f12.occupied = vec![(0x28_0000_0000, 0x30_0000_0001)]; // touches base 0x30_0000_0000
    assert!(matches!(
        plan_window(0x30_0000_0000, 0x2_0000_0000, &f12, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::OverlapsOccupied { .. }))
    ));
    let mut f13 = facts.clone();
    f13.occupied = vec![(0x28_0000_0000, 0x30_0000_0000)]; // adjacent, no overlap
    assert!(plan_window(0x30_0000_0000, 0x2_0000_0000, &f13, &ok_mtrr_plain(), Some(true)).is_ok());

    // Existing high window refusal.
    let mut f14 = facts.clone();
    f14.existing_high_window = Some((0x20_0000_0000, 0x30_0000_0000));
    assert!(matches!(
        plan_window(base, len, &f14, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::ExistingHighWindow))
    ));

    // Page-table evidence.
    assert!(matches!(
        plan_window(base, len, &facts, &ok_mtrr_plain(), None),
        Err(WidenError::Window(WindowReason::PageTablesNotChecked))
    ));
    assert!(matches!(
        plan_window(base, len, &facts, &ok_mtrr_plain(), Some(false)),
        Err(WidenError::Window(WindowReason::PageTablesNotMapped))
    ));
}

#[test]
fn window_planner_amd_requires_positive_verification() {
    let mut facts = intel_facts();
    facts.vendor = CpuRouteVendor::Amd;
    facts.intel_host_bridge = false;
    facts.intel_touud = None;
    facts.amd_top_mem2 = Some(0x1_0000_0000);
    facts.amd_anchor = Some((0x40_0000_0000, 0x40_4000_0000));
    let base = 0x20_0000_0000u64;
    let len = 0x10_0000_0000u64;

    // Missing fabric evidence -> refuse.
    assert!(matches!(
        plan_window(base, len, &facts, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::AmdFabricUnverified))
    ));
    // Unverified ID / empty ranges.
    facts.amd_fabric = Some(AmdFabricRoute {
        id_matched: false,
        rw_ranges: vec![(0, 0x100_0000_0000)],
    });
    assert!(matches!(
        plan_window(base, len, &facts, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::AmdFabricUnverified))
    ));
    facts.amd_fabric = Some(AmdFabricRoute {
        id_matched: true,
        rw_ranges: vec![(0, 0x100_0000_0000)],
    });
    // No anchor -> refuse.
    let mut no_anchor = facts.clone();
    no_anchor.amd_anchor = None;
    assert!(matches!(
        plan_window(base, len, &no_anchor, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::AmdFabricNoAnchor))
    ));
    // Anchor not covered by any enabled range -> refuse.
    let mut bad_anchor = facts.clone();
    bad_anchor.amd_anchor = Some((0x200_0000_0000, 0x200_4000_0000));
    assert!(matches!(
        plan_window(base, len, &bad_anchor, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::AmdFabricAnchorNotRouted))
    ));
    // Fabric covers the anchor but not the requested window.
    let mut narrow = facts.clone();
    narrow.amd_fabric = Some(AmdFabricRoute {
        id_matched: true,
        rw_ranges: vec![(0x40_0000_0000, 0x41_0000_0000)],
    });
    assert!(matches!(
        plan_window(base, len, &narrow, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::AmdFabricWindowNotRouted))
    ));
    // Positive verification: both anchor and window covered, TOP_MEM2 floor.
    let plan = plan_window(base, len, &facts, &ok_mtrr_plain(), Some(true)).expect("amd plan");
    assert_eq!(plan.route, RouteKind::AmdFabric);
    // TOP_MEM2 above window base -> floor refusal.
    let mut high_top = facts.clone();
    high_top.amd_top_mem2 = Some(0x30_0000_0000);
    assert!(matches!(
        plan_window(base, len, &high_top, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::BelowMemoryEnd { .. }))
    ));
    // Missing TOP_MEM2 -> refuse.
    let mut no_top = facts.clone();
    no_top.amd_top_mem2 = None;
    assert!(matches!(
        plan_window(base, len, &no_top, &ok_mtrr_plain(), Some(true)),
        Err(WidenError::Window(WindowReason::AmdTopMem2Unreadable))
    ));
}

#[test]
fn mtrr_classification_matrix() {
    assert_eq!(classify_mtrr(&[0, 1, 0]), Ok(MtrrPlan::UncachedOrWc));
    assert_eq!(classify_mtrr(&[6, 6, 6]), Ok(MtrrPlan::DxeSetUncached));
    assert_eq!(classify_mtrr(&[]), Err(WindowReason::MtrrNoSamples));
    assert_eq!(classify_mtrr(&[0, 6]), Err(WindowReason::MtrrMixed));
    assert_eq!(classify_mtrr(&[4]), Err(WindowReason::MtrrMixed));
    assert_eq!(classify_mtrr(&[5]), Err(WindowReason::MtrrMixed));
    assert_eq!(classify_mtrr(&[0xFF]), Err(WindowReason::MtrrUnsupported { ty: 0xFF }));

    let facts = intel_facts();
    let plan = plan_window(
        0x20_0000_0000,
        0x10_0000_0000,
        &facts,
        &[6, 6, 6, 6],
        Some(true),
    )
    .expect("wb plan");
    assert_eq!(plan.mtrr, MtrrPlan::DxeSetUncached);
    assert!(matches!(
        plan_window(0x20_0000_0000, 0x10_0000_0000, &facts, &[0, 6], Some(true)),
        Err(WidenError::Window(WindowReason::MtrrMixed))
    ));
}

#[test]
fn auto_window_selects_natural_aligned_free_slot() {
    // Z170-A-like geometry: 64 GiB+ memory end, 39-bit physical ceiling.
    // floor 0x10_8000_0000 -> next 64 GiB boundary = 0x20_0000_0000.
    let mut facts = intel_facts();
    facts.physical_bits = 39;
    facts.memory_end = 0x10_8000_0000;
    facts.intel_touud = Some(0x10_8000_0001);
    assert_eq!(
        auto_window(&facts),
        Ok((0x20_0000_0000, AUTO_WINDOW_LEN))
    );

    // An occupied range inside the first slot advances to the next
    // 64 GiB boundary.
    facts.occupied = vec![(0x24_0000_0000, 0x25_0000_0000)];
    assert_eq!(
        auto_window_with_len(&facts, AUTO_WINDOW_LEN),
        Ok((0x30_0000_0000, AUTO_WINDOW_LEN))
    );

    // TOUUD floor above memory_end: start at 64 GiB boundary, then jump
    // to the first slot at/above the CPU forwarding floor.
    let mut f2 = intel_facts();
    f2.physical_bits = 40;
    f2.memory_end = 0x1_0000_0000;
    f2.intel_touud = Some(0x10_8000_0000);
    f2.occupied = vec![];
    assert_eq!(
        auto_window(&f2),
        Ok((0x20_0000_0000, AUTO_WINDOW_LEN))
    );

    // 36-bit physical ceiling (64 GiB - 1) cannot host a 64 GiB slot.
    let mut f3 = intel_facts();
    f3.physical_bits = 36;
    assert!(matches!(
        auto_window(&f3),
        Err(WidenError::Window(WindowReason::AutoNoWindow { .. }))
    ));

    // Mobile and invalid length still fail closed.
    let mut f4 = intel_facts();
    f4.mobile = true;
    assert!(matches!(
        auto_window(&f4),
        Err(WidenError::Window(WindowReason::Mobile))
    ));
    assert!(matches!(
        auto_window_with_len(&facts, 0x1000),
        Err(WidenError::Window(WindowReason::NotAligned))
    ));
}

#[test]
fn auto_window_scales_for_multi_gpu_len() {
    // Multi-GPU auto sizing requests 64 GiB per active ReBAR GPU. The same
    // natural-aligned search must step by the full (larger) window length
    // and refuse cleanly when the physical ceiling cannot host it.
    let mut facts = intel_facts();
    facts.physical_bits = 39;
    facts.memory_end = 0x10_8000_0000;
    facts.intel_touud = Some(0x10_8000_0001);
    facts.occupied.clear();
    let two = AUTO_WINDOW_LEN * 2; // 128 GiB
    assert_eq!(
        auto_window_with_len(&facts, two),
        Ok((0x20_0000_0000, two))
    );

    // An occupied range inside the first 128 GiB slot advances by one full
    // 128 GiB, not by 64 GiB.
    facts.occupied = vec![(0x30_0000_0000, 0x31_0000_0000)];
    assert_eq!(
        auto_window_with_len(&facts, two),
        Ok((0x40_0000_0000, two))
    );

    // 37-bit physical ceiling (128 GiB) cannot host a 128 GiB slot above
    // the 4 GiB floor: fail closed with AutoNoWindow.
    facts.occupied.clear();
    facts.physical_bits = 37;
    assert!(matches!(
        auto_window_with_len(&facts, two),
        Err(WidenError::Window(WindowReason::AutoNoWindow { .. }))
    ));
}

#[test]
fn pair_demand_matches_stage_b_formula() {
    let gib = 1u64 << 30;
    let mib = 1u64 << 20;
    // 13/7 = 8 GiB select and advertise top -> 8 GiB demand.
    assert_eq!(pair_demand_bytes(13, 7), Some(8 * gib));
    // 11/9 = 2 GiB select, top_idx 15 -> 32 GiB advertised demand wins.
    assert_eq!(pair_demand_bytes(11, 9), Some(32 * gib));
    // One side 0 uses the other side (loader "0 = not written").
    assert_eq!(pair_demand_bytes(0, 7), Some(8 * gib));
    assert_eq!(pair_demand_bytes(13, 0), Some(8 * gib));
    // 0/0 is the skip spelling, not a 1 MiB demand.
    assert_eq!(pair_demand_bytes(0, 0), None);
    assert_eq!(pair_demand_bytes(8, 1), Some(256 * mib));
    // Domain guards.
    assert_eq!(pair_demand_bytes(44, 0), None);
    assert_eq!(pair_demand_bytes(13, 16), None);
}

#[test]
fn auto_layout_packs_actual_gpu_demands() {
    let gib = 1u64 << 30;
    let mib = 1u64 << 20;
    let d8 = 8 * gib;
    let d16 = 16 * gib;
    let head = 64 * mib;

    // One 8 GiB GPU needs only its demand + sibling headroom, not 64 GiB.
    assert_eq!(
        auto_layout(&[(d8, head)]),
        Ok(AutoWindowLayout {
            len: d8 + head,
            base_align: d8,
        })
    );

    // The user's case: two 8 GiB GPUs on a board with a 64 GiB high region.
    // Packing reserves 8 GiB + headroom, then aligns the second card to the
    // next 8 GiB boundary: ~24.06 GiB total (plus 8 GiB base alignment),
    // not 2 x 64 GiB = 128 GiB.
    let l2 = auto_layout(&[(d8, head), (d8, head)]).expect("two-card layout");
    assert_eq!(l2.base_align, d8);
    assert_eq!(l2.len, 24 * gib + head);
    assert!(l2.len < 64 * gib);
    assert_eq!(l2.len, 0x6_0400_0000);

    // Descending packing: 16 GiB + 8 GiB demands pack contiguously when
    // aligned; base alignment is the largest aperture (16 GiB).
    let mixed = auto_layout(&[(d8, 0), (d16, 0)]).expect("mixed layout");
    assert_eq!(mixed.base_align, d16);
    assert_eq!(mixed.len, 24 * gib);

    // Headroom is rounded up to 1 MiB.
    let tiny = auto_layout(&[(256 * mib, 1)]).expect("tiny headroom");
    assert_eq!(tiny.len, 257 * mib);

    // Fail closed on empty/zero/non-power-of-two demands.
    assert!(matches!(
        auto_layout(&[]),
        Err(WidenError::Window(WindowReason::ZeroLength))
    ));
    assert!(matches!(
        auto_layout(&[(0, 0)]),
        Err(WidenError::Window(WindowReason::NotAligned))
    ));
    assert!(matches!(
        auto_layout(&[(6 * gib, 0)]),
        Err(WidenError::Window(WindowReason::NotAligned))
    ));
}

#[test]
fn auto_window_aligns_base_to_largest_aperture_not_window_len() {
    // Z170-A-like facts: floor 66 GiB, 39-bit physical ceiling. Two 8 GiB
    // GPUs with 64 MiB headroom -> len 24 GiB + 64 MiB, base alignment
    // 8 GiB -> base 72 GiB (0x12_0000_0000), end ~96 GiB, inside the
    // 512 GiB ceiling. Requiring a 128 GiB-aligned base would have failed
    // on a cramped high region even though the actual demand fits.
    let mut facts = intel_facts();
    facts.physical_bits = 39;
    facts.memory_end = 0x10_8000_0000;
    facts.intel_touud = Some(0x10_8000_0001);
    facts.occupied.clear();
    let layout = auto_layout(&[(8 << 30, 64 << 20), (8 << 30, 64 << 20)]).unwrap();
    assert_eq!(
        auto_window_with_len_align(&facts, layout.len, layout.base_align),
        Ok((0x12_0000_0000, layout.len))
    );

    // An occupied range inside the first candidate advances to the next
    // 8 GiB-aligned boundary at/after the candidate end.
    facts.occupied = vec![(0x14_0000_0000, 0x15_0000_0000)]; // 80..84 GiB
    // Candidate end 96 GiB + 64 MiB rounds up to the next 8 GiB boundary:
    // 104 GiB (0x1a_0000_0000), not 128 GiB.
    assert_eq!(
        auto_window_with_len_align(&facts, layout.len, layout.base_align),
        Ok((0x1a_0000_0000, layout.len))
    );

    // Invalid base alignment fails closed.
    assert!(matches!(
        auto_window_with_len_align(&facts, layout.len, 0x1000),
        Err(WidenError::Window(WindowReason::NotAligned))
    ));
}

#[test]
fn sample_addresses_cover_window_without_overflow() {
    let s = sample_addresses(0x20_0000_0000, 0x10_0000_0000);
    assert!(s.len() <= 66);
    assert_eq!(s.first().copied(), Some(0x20_0000_0000));
    assert_eq!(s.last().copied(), Some(0x20_0000_0000 + 0x10_0000_0000 - 1));
    assert!(s.windows(2).all(|w| w[0] < w[1]));
    let small = sample_addresses(0x20_0000_0000, 0x100000);
    assert_eq!(small, vec![0x20_0000_0000, 0x20_000F_FFFF]);
    assert!(sample_addresses(0, 0).is_empty());
    assert!(sample_addresses(u64::MAX, 2).is_empty());
}

#[test]
fn more_archived_dsdts_scan_and_rename() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
    for rel in [
        "docs/evidence/acpi-patch-y9000k-331/round3-success-20261215/acpi/dsdt.aml",
        "docs/evidence/d297-usb4-egpu-hang/acpi/dsdt.aml",
    ] {
        let b = std::fs::read(format!("{root}/{rel}")).expect(rel);
        let plan = plan_bus_crs(&[b.as_slice()]).expect("archived DSDT plan");
        assert_eq!(&plan.bus_name, b"PC00", "{rel}");
        assert!(plan.old_is_method, "{rel}");
        assert_eq!(&b[plan.rename_off..plan.rename_off + 4], b"_CRS", "{rel}");
        let mut patched = b.clone();
        let edit = rename_edit(&plan);
        apply_rename(&mut patched, &edit).expect("apply");
        assert!(verify_renamed(&patched, &edit));
        assert!(checksum_ok(&patched));
        assert!(rollback_rename(&mut patched, &edit, b[ACPI_CKSUM_OFF]));
        assert_eq!(patched, b);
    }
}
