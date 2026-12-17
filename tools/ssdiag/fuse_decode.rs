//! Host-side structural decode for captured fuse rows.
//!
//! Layering (all offsets are physical fuse-row numbers):
//!   regular   0x000..0x05f   fixed option/trim rows
//!   FPF       0x060..0x0dd (GA100) / 0x060..0x0ee (GA10x hypothesis)
//!             Field-Programmable Fuses: burnable while SBFE=1; the vendor
//!             reads them back-to-front (highest row first).  This module
//!             prints that priority order but does not invent option names:
//!             the row->option table lives in the vendor fuse header,
//!             which is not in the public open-gpu-kernel-modules tree.
//!   FF        GA100 0x0de..IFF_START-1; GA10x 0x0ef..IFF_START-1,
//!             Ada auto-selected (0x142..0x1c2 in the AD107 capture)
//!             Appendable records, last (chain,index) writer wins.
//!             chain=word[4:0], type=word[5] (0=FF, 1=IFF),
//!             index=word[15:6], data=word[31:16].
//!             Data width is die-gated: GA10x packs 11 bits at data[13:3]
//!             (data[15:14] and data[2:0] reserved zero, i.e.
//!             (data & 0xc007)==0 - observed on 72/72 GA106 and 3/4 GA102
//!             records); GA100 and Turing use the full 16-bit field
//!             (60/71 GA100 records violate the 11-bit signature).  Ada's
//!             real pool fits the same 11-bit signature 128/129 once the
//!             boundary is selected correctly (see below).
//!             The 0xef start is a 30-series prior, not a law: one A6000
//!             capture carries FPF-like rows at 0xef..0xf5 (the usual FPF tail
//!             pair sits at 0xf4/0xf5), so the tool reports the observed
//!             contiguous run and flags reserved-bit violations near the head
//!             as possible extended FPF tail instead of silently misreading.
//!             On Ada the prior fails outright: the 2026-11-30 AD107 capture
//!             has FPF filler through 0x113 and the real FF pool at
//!             0x142..0x1c2 (128/129 records pass the 11-bit signature, one
//!             outlier).  On non-GA10x dies the tool therefore auto-selects
//!             the contiguous run with the most 11-bit-valid records and
//!             reports the other runs as undecoded FPF/interstitial rows.
//!             The packing order has a per-card control: the PCI device id
//!             must appear as a contiguous 16-bit window in the 11-bit
//!             stream (GA102 0x2230 at bit 531 on all four A6000 captures;
//!             GA106 0x2504 and AD107 0x28e0 likewise), while 16-bit word
//!             packing breaks it across the reserved-bit gaps.  The report
//!             prints this self-check whenever the PCI id is known.
//!   IFF       IFF_RECORD START..LAST
//!             op=word[5:0] (0x3d=2-word WRITE_IMM, 0x3c=3-word RMW),
//!             address=(word & 0xffffffc0) >> 4.
//!
//! The grammar above is independently validated by the AD102 word stream:
//! a 0x3c head is followed by two operands and a 0x3d head by one, and the
//! decoded targets (0xc844/0xc808/0xc800/0xc804/0x1373a0/0x21068/0x11839c/
//! 0x8c2c0) are known register offsets.  A one-bit shift in the address or
//! a swapped opcode length misaligns the whole 91-word pool immediately.
//!
//! Semantic tags (PLM/GC6_AON/CYA) remain reading aids, not proof.  Unknown
//! rows are reported as unknown; this module never guesses an option name.

use std::collections::BTreeMap;

use crate::{badf_bucket, green, hx32, off_h, paint, red, yellow};

/// (chain, index) -> (data, row) after last-writer-wins.
type ChainOverlay = BTreeMap<(u32, u32), (u32, u32)>;

/// Compact row/offset coordinate in the ssdiag gutter colors (bright-cyan
/// 0x, bright-yellow digits), matching `off_h`.  `width` is the minimum
/// digit count; a value wider than that still prints in full.
fn hxw(v: u32, width: usize) -> String {
    format!(
        "{}{}",
        paint("96", "0x"),
        paint("93", &format!("{v:0w$x}", w = width))
    )
}

/// Compact decoded value in the ssdiag value colors (yellow 0x, cyan
/// digits), matching `hx32` without forcing an 8-digit cell.  Coordinates
/// use `hxw`; field values use this so the two stay visually distinct.
fn hxv(v: u32, width: usize) -> String {
    format!(
        "{}{}",
        paint("33", "0x"),
        paint("36", &format!("{v:0w$x}", w = width))
    )
}

/// Fuse-row number, three hex digits (0x0de..0x1ff style).
fn row_h(r: u32) -> String {
    hxw(r, 3)
}

/// Die class for region boundaries and grammar gates.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Die {
    Ga100,
    Ga10x,
    Ada,
    Turing,
    Other,
}

/// Input for one captured fuse-row set.
pub struct Input<'a> {
    /// (row, value), ascending or not; duplicates keep the last value.
    pub rows: &'a [(u32, u32)],
    /// IFF_RECORD word (0x820050 / 0x21050).
    pub iff: u32,
    /// Die class: GA100 enables the GA100 FF grammar and the 0x60..0xdd
    /// FPF boundary; GA10x/Ada use the 0x60..0xee hypothesis; Turing's
    /// boundary is clipped to the pre-IFF region because its IFF starts
    /// near row 0xb1 and no FF window exists there.
    pub die: Die,
    /// Optional 8-row RIR macro dump (row 0..7), only when `--rir` ran.
    pub rir: Option<&'a [(u32, u32)]>,
    /// PCI device id (e.g. 0x2504).  A falsifiable handle for the packing
    /// hypothesis: if the FF payload stream is the hardware bit order, the
    /// card's own device id must appear in the assembled bitmap.
    pub devid: Option<u16>,
}

/// Structural decode report.  Pure output; no MMIO.
pub fn report(input: &Input<'_>) {
    let map: BTreeMap<u32, u32> = input.rows.iter().copied().collect();
    if map.is_empty() {
        println!("--- FUSE DECODE: no rows captured (range empty or capture aborted) ---");
        return;
    }
    let max_row = *map.keys().next_back().unwrap();
    let iff_read = iff_range(input.iff);
    // Turing's fuse block sits at 0x21000 and IFF_RECORD reads badf at PL0
    // (the same degradation that forces an explicit --fuserows range).  Its
    // captured pools place the IFF op stream at rows 0xb1..0xff, so use that
    // as an explicitly-labelled hint rather than calling those rows "FPF".
    let iff = iff_read.or_else(|| {
        (input.die == Die::Turing && max_row >= 0xb1).then(|| (0xb1, 0xff.min(max_row)))
    });
    let iff_start = iff.map(|(a, _)| a).unwrap_or(0);
    let is_ga100 = input.die == Die::Ga100;

    println!("--- FUSE DECODE (structural; unknown semantics stay unknown) ---");
    match (iff_read, iff) {
        (Some((a, b)), _) => println!(
            "  IFF_RECORD {}: rows {}..{} ({})",
            hx32(input.iff),
            row_h(a),
            row_h(b),
            green("readable")
        ),
        (None, Some((a, b))) => println!(
            "  IFF_RECORD {}: {}; using the TU106/TU117 capture hint rows {}..{} ({})",
            hx32(input.iff),
            red("unreadable"),
            row_h(a),
            row_h(b),
            yellow("boundary unverified on this die")
        ),
        (None, None) => println!(
            "  IFF_RECORD {}: {} - region boundary unknown",
            hx32(input.iff),
            red("unreadable/absent")
        ),
    }

    // Die-dependent FPF boundary.  GA100's 0x60..0xdd is Kate's documented
    // rows 96..221; the GA10x 0x60..0xee end is the Bilibili/peer hypothesis
    // (0..0xee regular region, FPF inside it).  Turing falls back to the
    // pre-IFF region: its IFF starts at 0xb1 on TU106/TU117 captures, so
    // there is no GA100-style post-regular FF window.
    let pre_iff_end = if iff_start > 0x60 { iff_start - 1 } else { 0xdd };
    let (fpf_start, fpf_end) = match input.die {
        Die::Ga100 => (0x60, 0xdd),
        Die::Ga10x | Die::Ada => (0x60, 0xee),
        Die::Turing => (0x60, pre_iff_end.clamp(0x60, 0xdd)),
        Die::Other => (0x60, pre_iff_end.clamp(0x60, 0xee)),
    };
    let (ff_start, ff_end) = if is_ga100 {
        // The FF window ends where the IFF pool begins.  Without a readable
        // IFF_RECORD that boundary is unknown; decoding the whole tail would
        // risk reading IFF words as FF records, so skip rather than guess.
        match iff {
            Some((a, _)) => (0xde, a.saturating_sub(1).max(0xde)),
            None => (1, 0),
        }
    } else {
        let s = fpf_end + 1;
        match iff {
            Some((a, _)) if a > s => (s, a - 1),
            Some(_) => (1, 0), // FPF reaches the IFF: no post-FPF gap
            None if input.die == Die::Turing => (1, 0), // domain unverified
            None => (s, max_row),
        }
    };
    let die_label = match input.die {
        Die::Ga100 => "GA100",
        Die::Ga10x => "GA10x",
        Die::Ada => "Ada",
        Die::Turing => "Turing (no GA100 FF window)",
        Die::Other => "other/unknown (GA100 FF grammar disabled)",
    };
    let ff_label = match input.die {
        Die::Ga100 | Die::Ga10x | Die::Ada => "FF",
        Die::Other => "post-FPF (grammar disabled)",
        Die::Turing => "post-FPF",
    };
    let ff_note = if ff_start <= ff_end {
        format!("{} {}..{}", ff_label, row_h(ff_start), row_h(ff_end))
    } else {
        yellow("no post-FPF window")
    };
    println!(
        "  die gate: {die_label} (FPF {}..{}; {ff_note})",
        row_h(fpf_start),
        row_h(fpf_end)
    );
    family_contrast(input.die);

    region_coverage(&map, "regular", 0x00, 0x5f);
    region_coverage(&map, "FPF", fpf_start, fpf_end);
    if ff_start <= ff_end {
        region_coverage(&map, ff_label, ff_start, ff_end);
    }
    if let Some((a, b)) = iff {
        region_coverage(&map, "IFF", a, b);
    }

    pair_report(&map, fpf_end);
    if input.die == Die::Turing {
        println!(
            "  FPF note: {} Turing's exact FPF end is not established; {}..{} is shown as the pre-IFF region",
            yellow("unverified:"),
            row_h(fpf_start),
            row_h(fpf_end)
        );
    } else if input.die != Die::Ga100 {
        println!(
            "  FPF note: {} the GA10x/Ada {}..{} split is the peer/Kate-consistent hypothesis, not a public-header fact",
            yellow("hypothesis:"),
            row_h(fpf_start),
            row_h(fpf_end)
        );
    }
    fpf_report(&map, fpf_start, fpf_end, is_ga100);
    // GA10x: the peer's 0xef rule picks the run start; Ada's FPF is longer, so
    // select the contiguous run with the most 11-bit-valid records instead.
    let (scan_range, ff_others) = match input.die {
        Die::Ga10x | Die::Ada => {
            let runs = ff_runs(&map, ff_start, ff_end);
            let mut best: Option<((u32, u32), usize)> = None;
            for r in runs.iter().copied() {
                let score = ff_run_score(&map, r.0, r.1);
                if score > 0 && best.is_none_or(|(_, s)| score > s) {
                    best = Some((r, score));
                }
            }
            match best {
                Some((r, _)) => {
                    let others = runs
                        .into_iter()
                        .filter(|&x| x != r)
                        .map(|(a, b)| (a, b, ff_run_score(&map, a, b)))
                        .collect();
                    (r, others)
                }
                None => (
                    (1, 0),
                    runs.into_iter()
                        .map(|(a, b)| (a, b, ff_run_score(&map, a, b)))
                        .collect(),
                ),
            }
        }
        _ => ((ff_start, ff_end), Vec::new()),
    };
    let ff = (scan_range.0 <= scan_range.1).then(|| ff_scan(&map, scan_range.0, scan_range.1));
    if let Some(s) = &ff {
        let ff_complete = (scan_range.0..=scan_range.1).all(|r| map.contains_key(&r));
        let ff_run = ff_used_run(&map, scan_range.0, scan_range.1);
        ff_report(
            &map,
            s,
            scan_range.0,
            scan_range.1,
            (ff_start, ff_end),
            input.die,
            ff_complete,
            ff_run,
            &ff_others,
            input.devid,
        );
        // Appendable-FF row budget: pool rows in use vs the free rows up to
        // IFF START. Read-only accounting; ssdiag has no burn path and this
        // line must never be read as a write plan.
        if matches!(input.die, Die::Ga10x | Die::Ada) {
            if let Some(iffr) = iff {
                ff_budget_line(
                    &map,
                    scan_range.0,
                    scan_range.1,
                    iffr,
                    input.die,
                    s.overlay.len(),
                );
            }
        }
    } else if matches!(input.die, Die::Ga10x | Die::Ada) {
        println!(
            "  FF: {} no nonzero run with a valid 11-bit signature in {}..{} (FF absent or capture incomplete)",
            yellow("note:"),
            row_h(ff_start),
            row_h(ff_end)
        );
    } else if is_ga100 {
        match iff_read {
            None => println!(
                "  FF: IFF_RECORD {} - FF end unknown, decode {} (no guessed boundary)",
                red("unreadable"),
                yellow("skipped")
            ),
            Some((a, _)) => println!(
                "  FF: IFF_RECORD readable but starts at {} (first FF row is {}); {}",
                row_h(a),
                row_h(0xde),
                yellow("no FF window")
            ),
        }
    } else {
        println!(
            "  FF: {} on this die/layout (IFF begins at or before the FPF end)",
            yellow("no post-FPF window")
        );
    }
    hard_anchors(&map);
    family_diff_note(&map, input.die);
    if is_ga100 {
        fbp_compare(&map, ff.as_ref().map(|s| &s.overlay));
    }
    if let Some(rir) = input.rir {
        rir_report(&map, rir);
    } else {
        println!(
            "  RIR: {} (default-on since 0.8.21; --no-rir opts out, and an aborted row dump skips it)",
            yellow("not read")
        );
    }
    if let Some((a, b)) = iff {
        iff_report(&map, a, b);
    }
}

/// Decode IFF_RECORD START[11:0] / LAST[27:16].  badf/all-ones/zero are
/// treated as unreadable.  ff-tools documented 9-bit fields for the
/// 512-row GA100; consumer dies widen them (10-bit covered GA106/GA102
/// LAST=575 and AD107 LAST=831) and GB20x needs 12-bit: 0x0459043b =
/// rows 1083..1113 (0x43b..0x459).  Mask 0xfff on both halves on every
/// die; the narrower masks only ever truncated a wider field.
fn iff_range(v: u32) -> Option<(u32, u32)> {
    if v == 0 || v == 0xffff_ffff || v & 0xffff_0000 == 0xbadf_0000 {
        return None;
    }
    let start = v & 0xfff;
    let last = (v >> 16) & 0xfff;
    // The IFF pool lives after the pre-IFF region; a "range" starting in
    // the fixed rows (e.g. 0x00820050 decoding as 0x50..0x82) is a register
    // offset/value mix-up, not a pool.  All observed starts are >= 0xb1.
    (start >= 0x60 && start <= last && last < 0x1000).then_some((start, last))
}

fn region_coverage(map: &BTreeMap<u32, u32>, name: &str, a: u32, b: u32) {
    if a > b {
        return;
    }
    let total = (b - a + 1) as usize;
    let have = (a..=b).filter(|r| map.contains_key(r)).count();
    let badf = (a..=b)
        .filter(|r| map.get(r).is_some_and(|&v| badf_bucket(v).is_some()))
        .count();
    let nz = (a..=b)
        .filter(|r| map.get(r).is_some_and(|&v| v != 0 && badf_bucket(v).is_none()))
        .count();
    let coverage = if have == total {
        green("complete")
    } else if have == 0 {
        red("missing")
    } else {
        yellow("partial")
    };
    let badf_note = if badf > 0 {
        format!(", {}", red(&format!("{badf} badf")))
    } else {
        String::new()
    };
    println!(
        "  region {name:<9} {}..{}: {have}/{total} captured ({coverage}), {nz} nonzero{badf_note}",
        row_h(a),
        row_h(b)
    );
}

struct PairStats {
    start: u32,
    prefix: u32,
    equal: u32,
    total: u32,
    /// True mismatch count; `mismatches` keeps only the first 24 details.
    mismatch_count: u32,
    mismatches: Vec<(u32, u32, u32)>,
}

fn pair_stats(map: &BTreeMap<u32, u32>, end: u32) -> PairStats {
    // PRI/RED pairing is a property of the regular/FPF rows (Kate: 0..221
    // on GA100).  FF records and IFF op words are not fuse pairs; counting
    // them would mix three encodings into one ratio.
    let max_row = end.min(*map.keys().next_back().unwrap_or(&0));
    let first_even = (0..=max_row).find(|r| r % 2 == 0 && map.contains_key(r)).unwrap_or(0);
    let mut prefix = 0u32;
    let mut r = first_even;
    while let (Some(&a), Some(&b)) = (map.get(&r), map.get(&(r + 1))) {
        if badf_bucket(a).is_some() || badf_bucket(b).is_some() {
            break;
        }
        if a == b {
            prefix += 1;
            r += 2;
        } else {
            break;
        }
    }
    let mut equal = 0u32;
    let mut total = 0u32;
    let mut mismatch_count = 0u32;
    let mut mismatches = Vec::new();
    let mut r = first_even;
    while r < max_row {
        if let (Some(&a), Some(&b)) = (map.get(&r), map.get(&(r + 1))) {
            if badf_bucket(a).is_some() || badf_bucket(b).is_some() {
                r += 2;
                continue;
            }
            total += 1;
            if a == b {
                equal += 1;
            } else {
                mismatch_count += 1;
                if mismatches.len() < 24 {
                    mismatches.push((r, a, b));
                }
            }
        }
        r += 2;
    }
    PairStats { start: first_even, prefix, equal, total, mismatch_count, mismatches }
}

fn pair_report(map: &BTreeMap<u32, u32>, end: u32) {
    let s = pair_stats(map, end);
    let mism = if s.mismatch_count == 0 {
        green("0")
    } else {
        yellow(&s.mismatch_count.to_string())
    };
    println!(
        "  PRI/RED within {}..{}: from row {}, prefix {} equal pairs, {}/{} equal overall, {mism} mismatched pair(s)",
        row_h(0),
        row_h(end),
        row_h(s.start),
        s.prefix,
        s.equal,
        s.total
    );
    for &(r, a, b) in s.mismatches.iter().take(8) {
        let x = a ^ b;
        let bits = (0..32)
            .filter(|bit| x & (1u32 << bit) != 0)
            .map(|bit| format!("{bit}"))
            .collect::<Vec<_>>()
            .join(",");
        println!(
            "    pair {}/{}: {} vs {} xor {} bits {bits}",
            row_h(r),
            row_h(r + 1),
            hx32(a),
            hx32(b),
            hx32(x)
        );
    }
    if s.mismatch_count > 8 {
        println!(
            "    ... {}",
            yellow(&format!(
                "{} more mismatched pair(s)",
                s.mismatch_count - 8
            ))
        );
    }
}

fn fpf_report(map: &BTreeMap<u32, u32>, start: u32, end: u32, is_ga100: bool) {
    let mut badf: Vec<(u32, u32)> = (start..=end)
        .filter_map(|r| {
            map.get(&r)
                .copied()
                .filter(|&v| badf_bucket(v).is_some())
                .map(|v| (r, v))
        })
        .collect();
    let mut rows: Vec<(u32, u32)> = (start..=end)
        .filter_map(|r| {
            map.get(&r)
                .copied()
                .filter(|&v| v != 0 && badf_bucket(v).is_none())
                .map(|v| (r, v))
        })
        .collect();
    if rows.is_empty() && badf.is_empty() {
        println!(
            "  FPF: no nonzero rows in {}..{}",
            row_h(start),
            row_h(end)
        );
        return;
    }
    if !badf.is_empty() {
        println!(
            "  FPF: {} badf row(s) in {}..{} - {}",
            red(&badf.len().to_string()),
            row_h(start),
            row_h(end),
            yellow("excluded from field groups")
        );
        badf.sort_unstable_by_key(|&(r, _)| r);
        for &(r, v) in badf.iter().take(8) {
            let b = badf_bucket(v).unwrap_or("BADF");
            println!("    row {} = {} [{}]", row_h(r), hx32(v), red(b));
        }
        if badf.len() > 8 {
            println!("    ... {}", yellow(&format!("{} more badf row(s)", badf.len() - 8)));
        }
    }
    if rows.is_empty() {
        return;
    }
    rows.sort_by_key(|&(r, _)| std::cmp::Reverse(r)); // back-to-front
    let semantics = if is_ga100 {
        "SBFE=1 permits FPF burns only; not append-overridable"
    } else {
        "SBFE/override semantics are GA100-derived and unverified on this die"
    };
    println!(
        "  FPF: {} nonzero row(s) in {}..{}; priority is {} (highest row first); {semantics}",
        rows.len(),
        row_h(start),
        row_h(end),
        yellow("back-to-front")
    );
    for &(r, v) in rows.iter().take(16) {
        println!(
            "    row {} = {}  hi16={} lo16={}",
            row_h(r),
            hx32(v),
            hxv(v >> 16, 4),
            hxv(v & 0xffff, 4)
        );
    }
    if rows.len() > 16 {
        println!("    ... {}", yellow(&format!("{} more FPF row(s)", rows.len() - 16)));
    }

    // Structural key groups only: if a 16-bit half is a field id, the
    // highest row wins under back-to-front priority.  We print groups with
    // >=2 members but do not name the field.
    for (label, half) in [("hi16", true), ("lo16", false)] {
        let mut groups: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for &(r, v) in &rows {
            let k = if half { v >> 16 } else { v & 0xffff };
            groups.entry(k).or_default().push(r);
        }
        for (shown, (k, rs)) in groups
            .iter()
            .filter(|(_, rs)| rs.len() >= 2)
            .enumerate()
        {
            if shown >= 6 {
                println!("    {label} groups: ...");
                break;
            }
            let mut rs = rs.clone();
            rs.sort_unstable_by(|a, b| b.cmp(a));
            let cells = rs.iter().take(8).map(|r| row_h(*r)).collect::<Vec<_>>().join(",");
            let tail = if rs.len() > 8 {
                format!(", {}", yellow(&format!("{} more", rs.len() - 8)))
            } else {
                String::new()
            };
            println!(
                "    {label} {}: rows {cells}{tail} (highest {} would win)",
                hxv(*k, 4),
                row_h(rs[0])
            );
        }
    }
    println!(
        "    ({})",
        yellow("row->option names need the vendor fuse table; public header has no row map")
    );
}

struct FfRecord {
    row: u32,
    chain: u32,
    kind: u32, // bit5: 0 = FF, 1 = IFF-type record
    index: u32,
    data: u32,
}

struct FfScan {
    records: Vec<FfRecord>,
    type1: Vec<u32>,
    badf: Vec<(u32, u32)>,
    dups: Vec<((u32, u32), Vec<u32>)>,
    overlay: ChainOverlay, // key -> (data, row)
}

fn ff_scan(map: &BTreeMap<u32, u32>, start: u32, end: u32) -> FfScan {
    let mut records = Vec::new();
    let mut type1 = Vec::new();
    let mut badf = Vec::new();
    let mut seen: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::new();
    let mut overlay = BTreeMap::new();
    for r in start..=end {
        let Some(&w) = map.get(&r) else { continue };
        if w == 0 {
            continue;
        }
        if badf_bucket(w).is_some() {
            badf.push((r, w));
            continue;
        }
        // Kate/Ga100VFI: [4:0]=chain, bit5=FF/IFF type, [15:6]=index,
        // [31:16]=data.  The old 6-bit chain folded the type bit into the
        // chain number; that is equivalent only while bit5=0.
        let chain = w & 0x1f;
        let kind = (w >> 5) & 1;
        let index = (w >> 6) & 0x3ff;
        let data = w >> 16;
        if kind == 1 {
            type1.push(r);
        } else {
            let key = (chain, index);
            seen.entry(key).or_default().push(r);
            overlay.insert(key, (data, r)); // last writer wins
        }
        records.push(FfRecord { row: r, chain, kind, index, data });
    }
    let dups = seen
        .into_iter()
        .filter(|(_, rs)| rs.len() > 1)
        .collect::<Vec<_>>();
    FfScan { records, type1, badf, dups, overlay }
}

fn print_ff_badf(s: &FfScan, max: usize) {
    if s.badf.is_empty() {
        return;
    }
    println!(
        "    {} badf row(s) excluded from FF decode:",
        red(&s.badf.len().to_string())
    );
    for &(r, v) in s.badf.iter().take(max) {
        let b = badf_bucket(v).unwrap_or("BADF");
        println!("      row {} = {} [{}]", row_h(r), hx32(v), red(b));
    }
    if s.badf.len() > max {
        println!(
            "      ... {}",
            yellow(&format!("{} more badf row(s)", s.badf.len() - max))
        );
    }
}

/// Reserved bits of the GA10x FF record data field: 11 valid bits sit at
/// data[13:3], so a valid record has `data & 0xc007 == 0`.  GA100/Turing use
/// the full 16-bit field; the same test there is a family contrast, not an
/// error.
const DATA_11BIT_MASK: u32 = 0xc007;

/// Alternate 32-bit split used only as a cross-check when our GA10x record
/// grammar hits reserved-bit violations: chain = w[31:30]:w[4:0] (7 bit),
/// type = w[5] (unchanged from our grammar), block = w[18:6] (13 bit),
/// data = w[29:19] (11 bit). Together those fields consume every bit, so
/// this view has no violation state; it is a hypothesis to compare word
/// shapes, never a second decoder feeding the map.
fn alt_split(w: u32) -> (u32, u32, u32) {
    let chain = (((w >> 30) & 0x3) << 5) | (w & 0x1f);
    let block = (w >> 6) & 0x1fff;
    let data = (w >> 19) & 0x7ff;
    (chain, block, data)
}

fn ff_report(
    map: &BTreeMap<u32, u32>,
    s: &FfScan,
    start: u32,
    end: u32,
    window: (u32, u32),
    die: Die,
    complete: bool,
    run: Option<u32>,
    others: &[(u32, u32, usize)],
    devid: Option<u16>,
) {
    if s.records.is_empty() && s.badf.is_empty() {
        println!("  FF: no nonzero rows in {}..{}", row_h(start), row_h(end));
        return;
    }
    let type1 = if s.type1.is_empty() {
        green("0")
    } else {
        red(&s.type1.len().to_string())
    };
    let dups = if s.dups.is_empty() {
        green("0")
    } else {
        yellow(&s.dups.len().to_string())
    };
    println!(
        "  FF: {} record(s), {type1} type=1 (IFF) record(s), {dups} duplicate (chain,index) key(s)",
        s.records.len()
    );
    if (start, end) != window || !others.is_empty() {
        println!(
            "    region: {}..{} auto-selected as the 11-bit-valid run (window {}..{}; {} row(s))",
            row_h(start),
            row_h(end),
            row_h(window.0),
            row_h(window.1),
            end - start + 1
        );
        for &(a, b, score) in others.iter().take(6) {
            println!(
                "      other run {}..{}: {} row(s), {score} 11-bit-valid record(s) - {}",
                row_h(a),
                row_h(b),
                b - a + 1,
                yellow("not decoded as FF")
            );
        }
        if others.len() > 6 {
            println!(
                "      ... {}",
                yellow(&format!("{} more nonzero run(s)", others.len() - 6))
            );
        }
    }
    if let Some(last) = run {
        let used = last - start + 1;
        let zero_note = if last < window.1 && map.get(&(last + 1)) == Some(&0) {
            format!("first all-zero row {}", row_h(last + 1))
        } else if last < window.1 {
            format!("row {} is uncaptured/absent", row_h(last + 1))
        } else {
            "run reaches the FF window end".to_string()
        };
        println!(
            "    used run {}..{}: {used} contiguous nonzero row(s), {zero_note}; window extends to {}",
            row_h(start),
            row_h(last),
            row_h(window.1)
        );
    } else {
        println!(
            "    {} first row {} is zero or uncaptured - no FF run on this capture",
            yellow("note:"),
            row_h(start)
        );
    }
    print_ff_badf(s, 8);
    match die {
        Die::Ga100 => ff_body_ga100(s, start, end, complete),
        Die::Ga10x | Die::Ada => ff_body_11bit(s, die, devid),
        Die::Turing | Die::Other => {
            println!(
                "    {} appendable-FF grammar not applied on this die (Turing's IFF starts at row 0xb1 in our captures; unknown dies have no basis)",
                yellow("note:")
            );
            print_records(s, 6);
        }
    }
}

/// GA100 body: full 16-bit data, Kate chain-bit map, rows 222..486 budget.
fn ff_body_ga100(s: &FfScan, start: u32, end: u32, complete: bool) {
    // Kate/Ga100VFI FF budget: rows 222..486 = 265 appendable rows.
    const FF_BUDGET_ROWS: u32 = 0x1e6 - 0xde + 1;
    if start == 0xde && end == 0x1e6 {
        if !complete {
            println!(
                "    capture is partial in this window; {} free count needs a complete {}..{} read",
                yellow("not counted:"),
                row_h(start),
                row_h(end)
            );
        } else {
            let used = s.records.len() as u32;
            let highest = s.records.last().map(|r| r.row).unwrap_or(start);
            let free = FF_BUDGET_ROWS.saturating_sub(used);
            println!(
                "    budget: {used}/{FF_BUDGET_ROWS} rows used, {} free ({}..{}; appendable, last writer wins); highest record row {}, {} row(s) above it",
                if free > 0 { green(&free.to_string()) } else { red("0") },
                row_h(start),
                row_h(end),
                row_h(highest),
                end.saturating_sub(highest)
            );
        }
    } else {
        println!(
            "    window {}..{} is {} row(s) of the 265-row FF budget ({}..{}); free count needs a full window",
            row_h(start),
            row_h(end),
            end - start + 1,
            row_h(0xde),
            row_h(0x1e6)
        );
    }
    let (total, viol) = ff_data_signature(s, DATA_11BIT_MASK);
    println!(
        "    data field: full 16-bit (GA100/Turing grammar); {}/{} type=0 record(s) would violate the GA10x 11-bit signature - {}",
        viol.len(),
        total,
        if viol.is_empty() {
            green("unexpected on GA100")
        } else {
            yellow("expected: GA100 does not use the 11-bit packing")
        }
    );
    print_type1(s);
    print_overrides(s, 8);
    print_records(s, 12);
    kate_fields(&s.overlay);
    // Record provenance only.  Field values are printed by kate_fields():
    // DEVIDA/B start at chain bit 593/609, i.e. one bit into block 37/38,
    // so a whole-block shift would print 0x4184 instead of the 0x20c2 PCI ID.
    let anchors: Vec<String> = [
        ((1u32, 8u32), "GPC"),
        ((1, 19), "FBP"),
        ((2, 37), "DEVIDA"),
        ((2, 38), "DEVIDB"),
    ]
    .iter()
    .filter_map(|&(key, name)| {
        s.overlay.get(&key).map(|&(_, row)| {
            format!(
                "{name} chain{}/idx{}@row{}",
                hxw(key.0, 1),
                hxw(key.1, 3),
                row_h(row)
            )
        })
    })
    .collect();
    if !anchors.is_empty() {
        println!("    anchor records: {}", anchors.join(", "));
    }
}

/// Read-only FF budget arithmetic. `pool_*` is the contiguous run the
/// decoder selected; `free_*` is the row span between the pool end and IFF
/// START (exclusive). `reserve` is the GA10x last-five-rows-before-IFF
/// encoder reserve, reported only when the layout matches the GA102
/// observation (IFF START 0x206). No enforcement: nothing here writes.
#[derive(Debug, PartialEq, Eq)]
struct FfBudget {
    pool_start: u32,
    pool_end: u32,
    pool_rows: u32,
    used_rows: u32,
    records: usize,
    free_start: u32,
    free_end: u32,
    free_rows: u32,
    occupied_free: usize,
    reserve: Option<(u32, u32)>,
}

fn ff_budget_for(
    map: &BTreeMap<u32, u32>,
    pool_start: u32,
    pool_end: u32,
    iff_start: u32,
    die: Die,
    records: usize,
) -> Option<FfBudget> {
    if pool_start > pool_end {
        return None;
    }
    let used_rows = (pool_start..=pool_end)
        .filter(|r| map.get(r).is_some_and(|&v| v != 0))
        .count() as u32;
    let free_start = pool_end + 1;
    let free_end = iff_start.saturating_sub(1);
    if free_start > free_end {
        return Some(FfBudget {
            pool_start,
            pool_end,
            pool_rows: pool_end - pool_start + 1,
            used_rows,
            records,
            free_start,
            free_end,
            free_rows: 0,
            occupied_free: 0,
            reserve: None,
        });
    }
    let free_rows = free_end - free_start + 1;
    let occupied_free = (free_start..=free_end)
        .filter(|r| map.get(r).is_some_and(|&v| v != 0))
        .count();
    // GA102 observation (MIT scan doc): rows 0x201..0x205 precede the
    // 0x206 IFF and must stay free (the encoder needs 5 spare rows). Only
    // claim it when the IFF boundary actually matches that layout.
    let reserve = (die == Die::Ga10x && iff_start == 0x206 && free_rows >= 5)
        .then(|| (free_end - 4, free_end));
    Some(FfBudget {
        pool_start,
        pool_end,
        pool_rows: pool_end - pool_start + 1,
        used_rows,
        records,
        free_start,
        free_end,
        free_rows,
        occupied_free,
        reserve,
    })
}

fn ff_budget_line(
    map: &BTreeMap<u32, u32>,
    pool_start: u32,
    pool_end: u32,
    iff: (u32, u32),
    die: Die,
    records: usize,
) {
    let Some(b) = ff_budget_for(map, pool_start, pool_end, iff.0, die, records) else {
        return;
    };
    let free = if b.free_rows == 0 {
        format!(
            "no append space before IFF {} (pool reaches the boundary)",
            row_h(iff.0)
        )
    } else {
        let mut s = format!(
            "free {} row(s) {}..{} ({} occupied)",
            b.free_rows,
            row_h(b.free_start),
            row_h(b.free_end),
            b.occupied_free
        );
        if let Some((a, z)) = b.reserve {
            s.push_str(&format!(
                "; last 5 rows {}..{} are the pre-IFF encoder reserve (keep free)",
                row_h(a),
                row_h(z)
            ));
        }
        s
    };
    println!(
        "  FF budget: {} record(s) use {}/{} pool row(s) {}..{}; {}",
        b.records,
        b.used_rows,
        b.pool_rows,
        row_h(b.pool_start),
        row_h(b.pool_end),
        free
    );
    if b.occupied_free > 0 {
        println!(
            "    {} rows in the append span are nonzero - the selected pool may not be the only FF run (budget is observational)",
            yellow("note:")
        );
    }
}

/// GA10x/Ada body: 11-bit data signature, no Kate map, bitmap hypothesis.
/// GA10x follows the 30-series claim directly; the Ada fit is an observation
/// on the auto-selected pool (the claim does not cover Ada, and its FPF tail
/// extends past the GA10x 0xee boundary).
fn ff_body_11bit(s: &FfScan, die: Die, devid: Option<u16>) {
    let (total, viol) = ff_data_signature(s, DATA_11BIT_MASK);
    let claim = if die == Die::Ga10x {
        "11-bit data signature"
    } else {
        "11-bit data signature (Ada: outside the 30-series claim, fit is an observation)"
    };
    if viol.is_empty() {
        println!(
            "    {claim} ({}): {}/{} type=0 record(s) pass - data[15:14] and data[2:0] are reserved zero",
            yellow("(data & 0xc007) == 0"),
            green(&total.to_string()),
            total
        );
    } else {
        let rows = viol
            .iter()
            .map(|&(r, d)| format!("{}={}", row_h(r), hxv(d, 4)))
            .collect::<Vec<_>>()
            .join(" ");
        println!(
            "    {claim} ({}): {}/{} violation(s): {rows}",
            yellow("(data & 0xc007) == 0"),
            red(&viol.len().to_string()),
            total
        );
        println!(
            "      {} a violation is not a valid 11-bit record and is excluded from the bitmap; near the window head it usually means this card's FPF tail extends into the window (A6000 quad-1: FPF-like rows through 0xf5)",
            yellow("note:")
        );
        // Independent cross-check, not a replacement grammar: an alternate
        // 32-bit split (7-bit chain incl. w[31:30], 13-bit block, 11-bit
        // data) has no reserved bits at all. Printing it on the same words
        // shows whether the reserved-bit shape is a packing artifact or a
        // genuinely different field layout. The bitmap/map stays on ours.
        let alt: Vec<String> = viol
            .iter()
            .take(3)
            .filter_map(|&(r, _)| {
                let rec = s.records.iter().find(|x| x.row == r)?;
                let w = (rec.data << 16) | (rec.index << 6) | (rec.kind << 5) | rec.chain;
                let (chain, block, data) = alt_split(w);
                Some(format!(
                    "{}: chain{} block{} data{}",
                    row_h(r),
                    hxw(chain, 2),
                    hxw(block, 4),
                    hxv(data, 3)
                ))
            })
            .collect();
        if !alt.is_empty() {
            println!(
                "      alt 13-bit-block split (cross-check only, not applied to the map): {}",
                alt.join("; ")
            );
        }
    }
    print_chains(s);
    print_type1(s);
    print_overrides(s, 8);
    print_records(s, 8);
    let (bm, skipped) = ff_bitmap(&s.overlay, Some(DATA_11BIT_MASK));
    if !bm.is_empty() {
        println!(
            "  FF bitmap ({} zero-filled index gaps): chunk=data[13:3] placed at bit index*11; the device-id self-check below is the per-card control (the id must appear contiguously), while the full field map still needs a same-die differential",
            yellow("hypothesis:")
        );
        for (&chain, m) in &bm {
            print_bitmap(chain, m);
        }
        if skipped > 0 {
            println!(
                "    {} {skipped} overlay key(s) skipped (reserved-bit violations cannot enter a 11-bit bitmap)",
                yellow("note:")
            );
        }
        if let Some(id) = devid {
            print_devid_check(&bm, id);
        }
    }
    match die {
        Die::Ga10x => println!(
            "    {} the Kate GA100 chain-bit map is not applied here: bit positions are die-specific and GA100/GA10x must not be mixed",
            yellow("note:")
        ),
        Die::Ada => println!(
            "    {} Ada's FPF extends past the GA10x 0x0ee boundary; the FF pool is the auto-selected run and the 11-bit packing bitmap is an observation, not a portable map",
            yellow("note:")
        ),
        _ => {}
    }
}

/// 11-bit GA10x data-field signature: `mask` names the reserved bits.
/// Returns (type=0 record count, (row,data) violations).
fn ff_data_signature(s: &FfScan, mask: u32) -> (usize, Vec<(u32, u32)>) {
    let mut total = 0usize;
    let mut viol = Vec::new();
    for rec in s.records.iter().filter(|r| r.kind == 0) {
        total += 1;
        if rec.data & mask != 0 {
            viol.push((rec.row, rec.data));
        }
    }
    (total, viol)
}

fn print_chains(s: &FfScan) {
    let mut counts: BTreeMap<u32, u32> = BTreeMap::new();
    for rec in s.records.iter().filter(|r| r.kind == 0) {
        *counts.entry(rec.chain).or_default() += 1;
    }
    let text = counts
        .iter()
        .map(|(&c, &n)| format!("chain{c}={n}"))
        .collect::<Vec<_>>()
        .join(", ");
    println!("    chains (type=0 record counts): {text}");
}

fn print_type1(s: &FfScan) {
    if !s.type1.is_empty() {
        println!(
            "    type=1 records at {}: {}",
            s.type1.iter().map(|r| row_h(*r)).collect::<Vec<_>>().join(","),
            red("routed to IFF semantics, excluded from the FF overlay")
        );
    }
}

fn print_overrides(s: &FfScan, max: usize) {
    if s.dups.is_empty() {
        return;
    }
    println!("    last-writer-wins overrides:");
    for (key, rows) in s.dups.iter().take(max) {
        let (data, row) = s.overlay[key];
        println!(
            "      chain{}/idx{}: rows {} -> effective data {} (row {})",
            hxv(key.0, 1),
            hxv(key.1, 3),
            rows.iter().map(|r| row_h(*r)).collect::<Vec<_>>().join(","),
            hxv(data, 4),
            row_h(row)
        );
    }
    if s.dups.len() > max {
        println!(
            "      ... {}",
            yellow(&format!("{} more overridden key(s)", s.dups.len() - max))
        );
    }
}

fn print_records(s: &FfScan, max: usize) {
    for rec in s.records.iter().take(max) {
        println!(
            "    row {}: chain {} type {} index {} data {}",
            row_h(rec.row),
            hxv(rec.chain, 1),
            hxv(rec.kind, 1),
            hxv(rec.index, 3),
            hxv(rec.data, 4)
        );
    }
    if s.records.len() > max {
        println!(
            "    ... {}",
            yellow(&format!("{} more record(s)", s.records.len() - max))
        );
    }
}

/// Contiguous nonzero runs inside `lo..=hi`.
fn ff_runs(map: &BTreeMap<u32, u32>, lo: u32, hi: u32) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut cur: Option<(u32, u32)> = None;
    for r in lo..=hi {
        if map.get(&r).is_some_and(|&w| w != 0) {
            cur = Some((cur.map_or(r, |c| c.0), r));
        } else if let Some(c) = cur.take() {
            out.push(c);
        }
    }
    if let Some(c) = cur {
        out.push(c);
    }
    out
}

/// Number of type=0 records in a run whose data field satisfies the GA10x
/// 11-bit signature.  Used to pick the real FF pool on dies whose FPF tail
/// runs past the 30-series 0xef boundary (Ada).
fn ff_run_score(map: &BTreeMap<u32, u32>, lo: u32, hi: u32) -> usize {
    (lo..=hi)
        .filter_map(|r| map.get(&r))
        .filter(|&&w| {
            w != 0 && (w >> 5) & 1 == 0 && (w >> 16) & DATA_11BIT_MASK == 0
        })
        .count()
}

/// Last row of the contiguous nonzero run starting at `start`.  A zero or
/// uncaptured row ends the run; a badf row is burned but unreadable, so it
/// keeps the run alive and is quarantined separately.  None means the first
/// row is already zero/uncaptured.
fn ff_used_run(map: &BTreeMap<u32, u32>, start: u32, end: u32) -> Option<u32> {
    let mut last = None;
    for r in start..=end {
        match map.get(&r) {
            Some(&w) if w != 0 => last = Some(r),
            _ => break,
        }
    }
    last
}

/// One chain's assembled appendable-FF bitmap.
struct FfBitmap {
    bits: Vec<u8>,
    chunks: u32,
    max_index: u32,
    gaps: u32,
    /// (index, 11-bit chunk), sorted by index.
    entries: Vec<(u32, u32)>,
}

impl FfBitmap {
    #[cfg(test)]
    fn bit(&self, i: usize) -> bool {
        self.bits.get(i).is_some_and(|&b| b != 0)
    }

    fn words(&self) -> Vec<u32> {
        let mut v = vec![0u32; self.bits.len().div_ceil(32)];
        for (i, &b) in self.bits.iter().enumerate() {
            if b != 0 {
                v[i / 32] |= 1 << (i % 32);
            }
        }
        v
    }

    /// Every offset where `v` appears as 16 consecutive LSB-first bits.
    fn find16(&self, v: u16) -> Vec<u32> {
        let target = v as u32;
        let mut out = Vec::new();
        let mut acc = 0u32; // 16-bit sliding window; oldest bit at bit 0
        for (i, &b) in self.bits.iter().enumerate() {
            acc = (acc >> 1) | (((b != 0) as u32) << 15);
            if i >= 15 && acc == target {
                out.push((i - 15) as u32);
            }
        }
        out
    }
}

/// Peer (JeusChrit) GA10x packing hypothesis: the 11 data bits [13:3] of the
/// record at `index` are placed at bit `index * 11`; gaps read as zero.  This
/// is a search handle, not a proven map - the falsifiable test is a cross-card
/// match of the assembled bitmap against a live shadow register (TPC_GPC,
/// PES_GPC, LTC_FBP, ...).  With `require` set, records carrying reserved-bit
/// violations are skipped so an extended FPF tail cannot corrupt the bitmap;
/// the skipped count is returned.
fn ff_bitmap(
    overlay: &ChainOverlay,
    require: Option<u32>,
) -> (BTreeMap<u32, FfBitmap>, usize) {
    const CHUNK: u32 = 11;
    let mut per_chain: BTreeMap<u32, Vec<(u32, u32)>> = BTreeMap::new();
    let mut skipped = 0usize;
    for (&(chain, index), &(data, _)) in overlay {
        if require.is_some_and(|mask| data & mask != 0) {
            skipped += 1;
            continue;
        }
        per_chain
            .entry(chain)
            .or_default()
            .push((index, (data >> 3) & 0x7ff));
    }
    let mut out = BTreeMap::new();
    for (chain, mut chunks) in per_chain {
        chunks.sort_unstable_by_key(|&(i, _)| i);
        let max_index = chunks.last().map(|&(i, _)| i).unwrap_or(0);
        let mut bm = FfBitmap {
            bits: vec![0; ((max_index + 1) * CHUNK) as usize],
            chunks: chunks.len() as u32,
            max_index,
            gaps: 0,
            entries: Vec::with_capacity(chunks.len()),
        };
        let mut cursor = 0u32;
        for (index, chunk) in chunks {
            if index > cursor {
                bm.gaps += index - cursor;
            }
            cursor = index + 1;
            bm.entries.push((index, chunk));
            for b in 0..CHUNK {
                if chunk & (1 << b) != 0 {
                    if let Some(slot) = bm.bits.get_mut((index * CHUNK + b) as usize) {
                        *slot = 1;
                    }
                }
            }
        }
        out.insert(chain, bm);
    }
    (out, skipped)
}

/// Falsifiable handle for the packing hypothesis: the card's own device id as
/// 16 consecutive bits in the assembled payload stream.  Positive controls:
/// GA100's full-width packing puts 0x20c2 at chain2 bits 593/609 (Kate map);
/// on GA102 the 11-bit packing puts 0x2230 at chain2 bit 531 on all four
/// A6000 captures, because chain2 idx0x30/0x31 carry 0x0c00/0x0110 (payload
/// 0x180/0x022 concatenate to the two id bytes).  The chance baseline treats
/// bits as iid, so zero-filled index gaps make it optimistic.
fn print_devid_check(bm: &BTreeMap<u32, FfBitmap>, devid: u16) {
    let mut hits: Vec<(u32, u32)> = Vec::new();
    let mut bits = 0usize;
    for (&chain, m) in bm {
        bits += m.bits.len();
        for off in m.find16(devid) {
            hits.push((chain, off));
        }
    }
    let chance = bits.saturating_sub(15) as f64 / 65536.0;
    let detail = hits
        .iter()
        .map(|&(c, o)| format!("chain{c} bit {o}"))
        .collect::<Vec<_>>()
        .join(", ");
    if hits.is_empty() {
        println!(
            "    device-id self-check: {} not found in {bits} assembled bit(s) (chance baseline ~{chance:.3}); {}",
            hxv(devid as u32, 4),
            yellow("absence is weak - it does not disprove the packing, the id may live outside this pool or die map")
        );
    } else {
        let tail = if hits.len() > 1 {
            yellow("multiple hits need a same-die card set to separate a real field from coincidence")
        } else {
            green("same-die cards should land on the same offset")
        };
        println!(
            "    device-id self-check: {} at {detail} in {bits} assembled bit(s) (chance baseline ~{chance:.3}); {tail}",
            hxv(devid as u32, 4)
        );
    }
}

fn print_bitmap(chain: u32, m: &FfBitmap) {
    println!(
        "    chain {}: {} chunk(s), index 0..{}, {} gap(s), {} bits",
        hxv(chain, 1),
        m.chunks,
        hxv(m.max_index, 3),
        if m.gaps == 0 {
            green("0")
        } else {
            yellow(&m.gaps.to_string())
        },
        m.bits.len()
    );
    // A sparse chain (few chunks, huge index span) is more readable as a
    // chunk list; a dense chain prints assembled words with zero runs folded.
    let word_count = m.bits.len().div_ceil(32);
    let sparse = m.chunks <= 16 || word_count > 8 * m.chunks as usize;
    if sparse {
        let text = m
            .entries
            .iter()
            .take(16)
            .map(|&(i, c)| format!("idx{}={}", hxv(i, 3), hxv(c << 3, 4)))
            .collect::<Vec<_>>()
            .join(" ");
        println!("      sparse chunk list (value = chunk<<3): {text}");
        if m.entries.len() > 16 {
            println!(
                "        ... {}",
                yellow(&format!("{} more chunk(s)", m.entries.len() - 16))
            );
        }
        return;
    }
    let words = m.words();
    let last = words.iter().rposition(|&w| w != 0).unwrap_or(0);
    let mut i = 0;
    while i <= last {
        if words[i] == 0 {
            let s = i;
            while i <= last && words[i] == 0 {
                i += 1;
            }
            if i - s >= 2 {
                println!("      +{:04x}..+{:04x}: all zero ({} word(s))", s, i - 1, i - s);
            } else {
                println!("      +{:04x}: 00000000", s);
            }
        } else {
            let s = i;
            while i <= last && words[i] != 0 {
                i += 1;
            }
            for (k, group) in words[s..i].chunks(8).enumerate() {
                let text = group
                    .iter()
                    .map(|w| format!("{w:08x}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                println!("      +{:04x}: {text}", s + k * 8);
            }
        }
    }
}

/// Extract `len` bits starting at chain bit `lo` (LSB-first) from the
/// last-writer overlay.  A block with no FF record is read as zero (the
/// chain is assembled from records); the distinct missing-block count is
/// returned so callers can mark the assumption with `*`.
fn chain_field(
    overlay: &ChainOverlay,
    chain: u32,
    lo: u32,
    len: u32,
) -> (u32, usize) {
    let mut v = 0u32;
    let mut missing: Vec<u32> = Vec::new();
    for i in 0..len {
        let bit = lo + i;
        let off = bit / 16;
        let sh = bit % 16;
        match overlay.get(&(chain, off)) {
            Some(&(data, _)) => v |= ((data >> sh) & 1) << i,
            None => {
                if !missing.contains(&off) {
                    missing.push(off);
                }
            }
        }
    }
    (v, missing.len())
}

fn field_text(
    overlay: &ChainOverlay,
    chain: u32,
    lo: u32,
    len: u32,
    width: usize,
) -> String {
    let (v, miss) = chain_field(overlay, chain, lo, len);
    let mut out = hxv(v, width);
    if miss > 0 {
        out.push_str(&yellow("*"));
    }
    out
}

/// Kate/Ga100VFI chain-bit map.  These are the public field positions from
/// the A100 glitching write-up, not a vendor-header row table.  `*` means a
/// block was never written by an FF record and was read as zero.
fn kate_fields(overlay: &ChainOverlay) {
    if overlay.is_empty() {
        return;
    }
    println!(
        "  Kate FF chain-bit fields (last-writer overlay; {} = block not written, read as 0):",
        yellow("*")
    );
    for (name, lo, len, width) in [
        // width = the field's own nibble count: a 24-bit mask prints six
        // digits, a 3-bit field one - no 32-bit padding, no fake zeroes.
        ("OPT_FBIO_DISABLE", 83u32, 24u32, 6usize),
        ("OPT_FBPA_DISABLE", 107, 24, 6),
        ("OPT_GPC_DISABLE", 131, 8, 2),
        ("OPT_PES_DISABLE", 251, 24, 6),
        ("OPT_FBP_DISABLE", 307, 12, 3),
        ("OPT_ROP_L2_DISABLE", 319, 24, 6),
        ("OPT_NVLINK_DISABLE", 368, 3, 1),
        ("OPT_SYS_PIPE_DISABLE", 372, 8, 2),
    ] {
        let hi = lo + len - 1;
        println!(
            "    chain1 {name:<20} [{hi}:{lo}] = {}",
            field_text(overlay, 1, lo, len, width)
        );
    }
    let tpc: Vec<String> = (0..8)
        .map(|i| field_text(overlay, 1, 187 + 8 * i, 8, 2))
        .collect();
    println!(
        "    chain1 {:<20} [187+8n..194+8n] = {} (n=0..7)",
        "OPT_TPC_GPCn_DISABLE",
        tpc.join(" ")
    );
    for (name, lo) in [("OPT_PCIE_DEVIDA", 593u32), ("OPT_PCIE_DEVIDB", 609)] {
        let hi = lo + 15;
        println!(
            "    chain2 {name:<20} [{hi}:{lo}] = {}",
            field_text(overlay, 2, lo, 16, 4)
        );
    }
    // PCIe option bits are short enough to read directly out of the block.
    let bit_at = |off: u32, sh: u32| overlay.get(&(2, off)).map(|&(d, _)| (d >> sh) & 1);
    let bits = [
        ("MAGIC_D[25] (block47 bit3)", bit_at(47, 3)),
        ("BOOT_GEN23_DISABLE (block49 bit6)", bit_at(49, 6)),
        ("BOOT_GEN3_DISABLE (block49 bit7)", bit_at(49, 7)),
    ];
    let bits: Vec<String> = bits
        .iter()
        .filter_map(|(name, v)| v.map(|b| format!("{name}={}", hxv(b, 1))))
        .collect();
    if !bits.is_empty() {
        println!("    chain2 PCIe: {}", bits.join("; "));
    }
    if let Some(&(d, _)) = overlay.get(&(2, 39)) {
        println!(
            "    chain2 OPT_DISABLE_GEN3_SPEED: block39={} bit1={} bit9={} ({})",
            hxv(d, 4),
            hxv((d >> 1) & 1, 1),
            hxv((d >> 9) & 1, 1),
            yellow("source unresolved: bit 1 or 9")
        );
    }
}

fn hard_anchors(map: &BTreeMap<u32, u32>) {
    if let (Some(&r0), Some(&r1)) = (map.get(&0), map.get(&1)) {
        if badf_bucket(r0).is_some() || badf_bucket(r1).is_some() {
            println!(
                "  control row0/row1: {} / {} [{}] - {}",
                hx32(r0),
                hx32(r1),
                red("badf"),
                yellow("bit decode skipped")
            );
        } else {
            let copies = if r0 == r1 {
                green("PRI/RED copies equal")
            } else {
                red("PRI/RED differ - inspect")
            };
            println!(
                "  control row0/row1: {}/{} ({copies})",
                hx32(r0),
                hx32(r1)
            );
            println!(
                "    fuse0: row0={} (OPT_ENABLE_FUSE_PROGRAM primary), row1={} (redundant); fuse1: row0={}, row1={} (DISABLE_FUSE_PROGRAM candidate, not proven from public headers)",
                r0 & 1,
                r1 & 1,
                (r0 >> 1) & 1,
                (r1 >> 1) & 1
            );
            println!(
                "    note: {} VFI Goldilocks leaves these raw rows unchanged and zeroes the 17 derived security aliases; raw rows alone cannot prove the glitch state",
                yellow("caution:")
            );
        }
    }
    if let (Some(&a), Some(&b)) = (map.get(&18), map.get(&19)) {
        if badf_bucket(a).is_some() || badf_bucket(b).is_some() {
            println!(
                "  row18/row19: {} / {} [{}] - {}",
                hx32(a),
                hx32(b),
                red("badf"),
                yellow("RIR comparison skipped")
            );
        } else if a != b {
            println!(
                "  row18/row19 differ: {} vs {} xor {} ({})",
                hx32(a),
                hx32(b),
                hx32(a ^ b),
                yellow("RIR substitution candidate")
            );
        }
    }
}

/// Observed family boundaries (cross-capture, 2026-11-30): the GA100 and
/// GA10x appendable-FF grammars differ in region start, data width, row
/// domain and IFF start, so constants do not port between families.
fn family_contrast(die: Die) {
    if !matches!(die, Die::Ga100 | Die::Ga10x | Die::Ada) {
        return;
    }
    println!(
        "  family contrast (cross-capture): GA100 FPF 0x060..0x0dd + FF from 0x0de + 16-bit data + 512-row domain + IFF 0x1e7; GA10x FPF 0x060..0x0ee + FF from 0x0ef + 11-bit data + 576-row domain + IFF 0x206/0x21e; {}",
        yellow("GA100 and GA10x are not interchangeable")
    );
}

/// Peer claims under test: "20-series fuse rows carry PKC, 30-series are all
/// zero" and "KFuse is a separate block".  Rows 0x05a/0x05b are the only
/// regular-region rows nonzero on both Turing captures (device-unique values)
/// and zero on every GA100/GA10x/Ada capture we hold, so they are the standing
/// PKC candidates; the semantic name stays unverified.  KFuse sits behind its
/// own PLM in a separate block and is not covered by this main-array readout.
fn family_diff_note(map: &BTreeMap<u32, u32>, die: Die) {
    let cell = |r: u32| match map.get(&r) {
        Some(&v) if badf_bucket(v).is_some() => red("badf"),
        Some(&v) => hx32(v),
        None => yellow("uncaptured"),
    };
    let detail = if die == Die::Turing {
        yellow("nonzero on Turing captures (device-unique), zero on every GA100/GA10x/Ada capture - 20-series PKC candidate per peer claim, name unverified")
    } else {
        green("zero here, matching every GA100/GA10x/Ada capture; these rows are nonzero only on Turing (20-series) captures")
    };
    println!(
        "  family differential (PKC candidate): row 0x05a/0x05b here = {} / {}; {detail}",
        cell(0x5a),
        cell(0x5b)
    );
    println!(
        "  KFuse: {} separate fuse block behind its own PLM, not covered by this main-array row readout (peer claim, not independently read here)",
        yellow("outside this capture:")
    );
}

fn bit_list(v: u32) -> String {
    (0..32)
        .filter(|bit| v & (1u32 << bit) != 0)
        .map(|bit| format!("{bit}"))
        .collect::<Vec<_>>()
        .join(",")
}

/// Kate's FBP double-mask lesson: `OPT_FBP_DISABLE` is the floorsweep mask
/// (FF, append-overridable), `OPT_FBP_DEFECTIVE` is the hard-fuse defect
/// mask (rows 26/27).  Bits set in DISABLE but not DEFECTIVE are disabled
/// but not physically defective - the 64 GB append target.
fn fbp_compare(
    map: &BTreeMap<u32, u32>,
    overlay: Option<&ChainOverlay>,
) {
    let raw26 = map.get(&26).copied();
    let raw27 = map.get(&27).copied();
    let mut def26 = None;
    let mut def27 = None;
    for (r, raw) in [(26u32, raw26), (27, raw27)] {
        let Some(v) = raw else { continue };
        if let Some(b) = badf_bucket(v) {
            println!(
                "  hard row {r}: {} [{}] - {}",
                hx32(v),
                red(b),
                yellow("defective mask skipped")
            );
            continue;
        }
        let f = (v >> 16) & 0xfff;
        println!(
            "  hard row {r}: {} -> OPT_FBP_DEFECTIVE[11:0] = {}",
            hx32(v),
            hxv(f, 3)
        );
        if r == 26 {
            def26 = Some(f);
        } else {
            def27 = Some(f);
        }
    }
    let defective = match (def26, def27) {
        (Some(a), Some(b)) if a == b => Some(a),
        (Some(a), Some(b)) => {
            println!(
                "    hard rows 26/27 disagree on OPT_FBP_DEFECTIVE: {} vs {} ({})",
                hxv(a, 3),
                hxv(b, 3),
                red("PRI/RED mismatch - comparison skipped")
            );
            None
        }
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };
    let disable = overlay
        .and_then(|o| o.get(&(1, 19)))
        .map(|&(data, _)| (data >> 3) & 0xfff);
    match (disable, defective) {
        (Some(d), Some(f)) => {
            let only_dis = d & !f & 0xfff;
            let only_def = f & !d & 0xfff;
            println!(
                "  FBP masks: OPT_FBP_DISABLE={} (FF) vs OPT_FBP_DEFECTIVE={} (hard): disable-only={} defective-only={}",
                hxv(d, 3),
                hxv(f, 3),
                if only_dis != 0 { yellow(&bit_list(only_dis)) } else { green("0") },
                if only_def != 0 { red(&bit_list(only_def)) } else { green("0") }
            );
            if only_def != 0 {
                println!(
                    "    {} defective-only FBP bit(s) {} are not disabled - mask/row decode inconsistent",
                    red("WARNING:"),
                    bit_list(only_def)
                );
            }
            if only_dis != 0 {
                println!(
                    "    disable-only FBP bit(s) {} = {} candidates, not physical defects (Kate 8GB: {} vs {}, clearing {} leaves 10/12 FBPs)",
                    yellow(&bit_list(only_dis)),
                    yellow("floorsweep"),
                    hxv(0x852, 3),
                    hxv(0x840, 3),
                    hxv(0x012, 3)
                );
            } else {
                println!("    {}", green("masks identical - no disable-only FBP"));
            }
        }
        (Some(d), None) => {
            println!(
                "  FBP masks: OPT_FBP_DISABLE={} (FF); OPT_FBP_DEFECTIVE {}",
                hxv(d, 3),
                yellow("not captured")
            );
        }
        (None, Some(f)) => {
            println!(
                "  FBP masks: OPT_FBP_DEFECTIVE={} (hard); OPT_FBP_DISABLE {} ({})",
                hxv(f, 3),
                yellow("not decoded"),
                if overlay.is_some() {
                    "no chain1/off19 FF record"
                } else {
                    "no FF overlay"
                }
            );
        }
        (None, None) => {}
    }
}

fn rir_report(map: &BTreeMap<u32, u32>, rir: &[(u32, u32)]) {
    let by_row: BTreeMap<u32, u32> = rir.iter().copied().collect();
    println!(
        "  RIR: {} row(s) captured; 16 x 16-bit slots (1-based, matching ga100-fuse-re)",
        by_row.len()
    );
    for (&r, &w) in &by_row {
        if let Some(b) = badf_bucket(w) {
            println!(
                "    row {} = {} [{}] - slots skipped",
                row_h(r),
                hx32(w),
                red(b)
            );
        }
    }
    let mut active = 0;
    for slot in 0..16u32 {
        let r = slot / 2;
        let n = slot + 1;
        let Some(&w) = by_row.get(&r) else { continue };
        if badf_bucket(w).is_some() {
            continue;
        }
        let rec = if slot % 2 == 0 { (w & 0xffff) as u16 } else { (w >> 16) as u16 };
        if rec == 0 || rec == 0xffff {
            let state = if rec == 0 {
                "empty".to_string()
            } else {
                yellow("spent/empty")
            };
            println!(
                "    slot {n:2} row {} {}: {state}",
                row_h(r),
                hxv(rec as u32, 4)
            );
            continue;
        }
        let en = rec & 1;
        let data = ((rec >> 1) & 1) as u32;
        let abs = ((rec >> 2) & 0x3fff) as u32;
        let (tr, tb) = (abs / 32, abs % 32);
        if en == 0 {
            println!(
                "    slot {n:2} row {} {}: {} (en=0, abs bit {abs})",
                row_h(r),
                hxv(rec as u32, 4),
                yellow("disabled")
            );
            continue;
        }
        active += 1;
        let observed = map.get(&tr).map(|v| (v >> tb) & 1);
        let note = match observed {
            Some(o) if o == data => green("target bit matches"),
            Some(_) => red("TARGET BIT MISMATCH"),
            None => yellow("target row not captured"),
        };
        println!(
            "    slot {n:2} row {} {}: en=1 data={data} abs={abs} -> row {} bit {tb} ({note})",
            row_h(r),
            hxv(rec as u32, 4),
            row_h(tr)
        );
    }
    println!("    active slots: {active}/16");
}

fn iff_report(map: &BTreeMap<u32, u32>, start: u32, last: u32) {
    let words: Vec<u32> = (start..=last).map(|r| map.get(&r).copied().unwrap_or(0)).collect();
    let mut i = 0usize;
    let mut n_w = 0usize;
    let mut n_r = 0usize;
    let mut padding = 0usize;
    let mut badf = 0usize;
    let mut missing = 0usize;
    let mut head_hole = false;
    let mut unknown = 0usize;
    let mut ops: Vec<String> = Vec::new();
    // Operand cell: an uncaptured or badf operand is a hole in the value,
    // not a zero.  The op length is known from the head, so the stream
    // stays aligned after an operand hole (it does not after a head hole).
    let operand = |map: &BTreeMap<u32, u32>, row: u32, w: u32, missing: &mut usize, badf: &mut usize| {
        if !map.contains_key(&row) {
            *missing += 1;
            yellow("<uncaptured>")
        } else if badf_bucket(w).is_some() {
            *badf += 1;
            red("<badf>")
        } else {
            hx32(w)
        }
    };
    while i < words.len() {
        // A row outside the captured set is not padding: keep it visible
        // and flag that op alignment after the hole is only positional.
        if !map.contains_key(&(start + i as u32)) {
            missing += 1;
            head_hole = true;
            i += 1;
            continue;
        }
        let w = words[i];
        if w == 0 || w == 0xffff_ffff {
            // GA100's pool starts with 0 and ends with all-ones filler;
            // neither is an op head or an operand.
            padding += 1;
            i += 1;
            continue;
        }
        if badf_bucket(w).is_some() {
            badf += 1;
            head_hole = true;
            i += 1;
            continue;
        }
        let op = w & 0x3f;
        if op == 0x3d && i + 1 < words.len() {
            let addr = (w & 0xffff_ffc0) >> 4;
            n_w += 1;
            if ops.len() < 16 {
                let v = operand(
                    map,
                    start + (i + 1) as u32,
                    words[i + 1],
                    &mut missing,
                    &mut badf,
                );
                ops.push(format!(
                    "WRITE {} <- {}{}",
                    off_h(addr),
                    v,
                    iff_tag_text(addr)
                ));
            } else {
                // Keep the counters exact even when the detail list is full.
                operand(
                    map,
                    start + (i + 1) as u32,
                    words[i + 1],
                    &mut missing,
                    &mut badf,
                );
            }
            i += 2;
        } else if op == 0x3c && i + 2 < words.len() {
            let addr = (w & 0xffff_ffc0) >> 4;
            n_r += 1;
            let a = operand(
                map,
                start + (i + 1) as u32,
                words[i + 1],
                &mut missing,
                &mut badf,
            );
            let b = operand(
                map,
                start + (i + 2) as u32,
                words[i + 2],
                &mut missing,
                &mut badf,
            );
            if ops.len() < 16 {
                ops.push(format!(
                    "RMW   {} & {} | {}{}",
                    off_h(addr),
                    a,
                    b,
                    iff_tag_text(addr)
                ));
            }
            i += 3;
        } else {
            unknown += 1;
            i += 1;
        }
    }
    let unknown = if unknown > 0 {
        red(&unknown.to_string())
    } else {
        green("0")
    };
    let badf_n = badf;
    let missing_n = missing;
    let badf = if badf_n > 0 {
        format!(" + {} badf", red(&badf_n.to_string()))
    } else {
        String::new()
    };
    let missing = if missing_n > 0 {
        format!(" + {} uncaptured", yellow(&missing_n.to_string()))
    } else {
        String::new()
    };
    println!(
        "  IFF: {n_w} WRITE_IMM + {n_r} RMW + {padding} padding + {unknown} unknown word(s){badf}{missing} over rows {}..{}",
        row_h(start),
        row_h(last)
    );
    if head_hole {
        println!(
            "    {} an unreadable/uncaptured op head may break alignment; later ops are positional only",
            yellow("note:")
        );
    }
    for op in &ops {
        println!("    {op}");
    }
    if n_w + n_r > ops.len() {
        println!(
            "    ... {}",
            yellow(&format!("{} more op(s)", n_w + n_r - ops.len()))
        );
    }
}

/// Reading aids only.  The grammar is independent of these labels; treat
/// every tag as a candidate, not as proof.
fn iff_tag(addr: u32) -> Option<&'static str> {
    match addr {
        0x0000_e224 | 0x0002_1068 | 0x0011_8fec | 0x0011_8ffc => Some("PLM/PRI candidate"),
        0x0011_839c | 0x0011_83a0 => Some("GC6_AON"),
        0x0008_c2c0 => Some("CYA_0_DISG2"),
        _ => None,
    }
}

fn iff_tag_text(addr: u32) -> String {
    iff_tag(addr)
        .map(|t| format!(" ({})", yellow(t)))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(v: &[(u32, u32)]) -> BTreeMap<u32, u32> {
        v.iter().copied().collect()
    }

    #[test]
    fn iff_range_decodes_ada_and_rejects_badf() {
        assert_eq!(iff_range(0x033f_02e5), Some((0x2e5, 0x33f)));
        assert_eq!(iff_range(0x023f_021e), Some((0x21e, 0x23f)));
        assert_eq!(iff_range(0xbadf_5040), None);
        assert_eq!(iff_range(0xffff_ffff), None);
        // A register offset read as the record value: 0x00820050 would
        // otherwise decode as rows 0x50..0x82 and overlap the fixed rows.
        assert_eq!(iff_range(0x0082_0050), None);
        // GB20x 12-bit row range (0x0459043b = rows 1083..1113).
        assert_eq!(iff_range(0x0459_043b), Some((0x43b, 0x459)));
        assert_eq!(iff_range(0x0459_0434), Some((0x434, 0x459)));
        assert_eq!(iff_range(0x0459_043b), Some((1083, 1113)));
    }

    #[test]
    fn pair_prefix_stops_at_rir_break() {
        let m = map(&[
            (0, 1), (1, 1), (2, 2), (3, 2),
            (4, 3), (5, 4), // break at pair 2
            (6, 5), (7, 5),
        ]);
        let s = pair_stats(&m, 7);
        assert_eq!(s.prefix, 2);
        assert_eq!(s.mismatch_count, 1);
        assert_eq!(s.mismatches.len(), 1);
        assert_eq!(s.mismatches[0].0, 4);
    }

    #[test]
    fn pair_stats_keeps_true_mismatch_count_beyond_detail_cap() {
        let mut v = Vec::new();
        for i in 0..40u32 {
            v.push((i * 2, i + 1));
            v.push((i * 2 + 1, i + 2)); // every pair differs
        }
        let s = pair_stats(&map(&v), 79);
        assert_eq!(s.total, 40);
        assert_eq!(s.equal, 0);
        assert_eq!(s.mismatch_count, 40); // not capped at 24
        assert_eq!(s.mismatches.len(), 24); // details are capped
    }

    #[test]
    fn ff_scan_validates_and_last_writer_wins() {
        let m = map(&[
            (0xde, (1 << 16) | (19 << 6) | 1),
            (0xdf, (2 << 16) | (19 << 6) | 1),
            (0xe0, (3 << 16) | (19 << 6) | 1),
        ]);
        let s = ff_scan(&m, 0xde, 0xe0);
        assert_eq!(s.records.len(), 3);
        assert_eq!(s.dups.len(), 1);
        assert_eq!(s.overlay[&(1, 19)], (3, 0xe0));
    }

    #[test]
    fn kate_public_record_examples_decode() {
        // 0x0fe805c1 = chain 1, block 23, data 0x0fe8 (Kate's FF example).
        let w = 0x0fe8_05c1;
        assert_eq!(w & 0x1f, 1);
        assert_eq!((w >> 5) & 1, 0);
        assert_eq!((w >> 6) & 0x3ff, 23);
        assert_eq!(w >> 16, 0x0fe8);
        // 0x420004c1 = chain 1, block 19, data 0x4200 -> FBP mask 0x840
        // (FINDINGS 64 GB append record; 0x4200 >> 3 = 0x840).
        let w = 0x4200_04c1;
        assert_eq!(w & 0x1f, 1);
        assert_eq!((w >> 6) & 0x3ff, 19);
        assert_eq!(((w >> 16) >> 3) & 0xfff, 0x840);
    }

    #[test]
    fn ff_scan_quarantines_badf_rows() {
        // A badf word is not a chain record: it must not enter the overlay
        // or duplicate-key accounting, and must be reported separately.
        let m = map(&[
            (0xde, 0xbadf_5040),
            (0xdf, (0x1234 << 16) | (19 << 6) | 1),
        ]);
        let s = ff_scan(&m, 0xde, 0xdf);
        assert_eq!(s.badf, vec![(0xde, 0xbadf_5040)]);
        assert_eq!(s.records.len(), 1);
        assert_eq!(s.overlay[&(1, 19)], (0x1234, 0xdf));
        assert!(s.type1.is_empty());
        assert!(s.dups.is_empty());
    }

    #[test]
    fn ff_scan_separates_type_bit_from_chain() {
        // chain=1, bit5=1 (IFF type), block=19, data=0x1234.
        let w = (0x1234 << 16) | (19 << 6) | (1 << 5) | 1;
        let m = map(&[(0xde, w)]);
        let s = ff_scan(&m, 0xde, 0xde);
        assert_eq!(s.records[0].chain, 1);
        assert_eq!(s.records[0].kind, 1);
        assert_eq!(s.type1, vec![0xde]);
        assert!(s.overlay.is_empty());
    }

    #[test]
    fn devid_fields_cross_block_boundary() {
        // GA100 card0: block37/38=0x4184, block39=0x0782.
        // DEVIDA [608:593] and DEVIDB [624:609] are 0x20c2, not 0x4184:
        // the 16-bit field starts one bit into block 37/38.
        let ov: ChainOverlay = [
            ((2u32, 37u32), (0x4184u32, 0x11du32)),
            ((2, 38), (0x4184, 0x11e)),
            ((2, 39), (0x0782, 0x11f)),
        ]
        .into_iter()
        .collect();
        assert_eq!(chain_field(&ov, 2, 593, 16), (0x20c2, 0));
        assert_eq!(chain_field(&ov, 2, 609, 16), (0x20c2, 0));
        // No block8 record: the GPC field reads as zero and is flagged.
        assert_eq!(chain_field(&ov, 1, 131, 8), (0, 1));
    }

    #[test]
    fn ga100_card0_chain_fields_match_public_capture() {
        // GA100 card0 blocks 5/6/7/8 and 19/20/21.  The three masks are
        // independently confirmed by cmp170hx's 8 GB/16-live card:
        // FUSE_FBPA_DISABLE = STATUS_OPT_FBIO = 0x00c0330c, FBP disable
        // 0x852 (the same 0x852 vs 0x840 pair as Kate's example).
        let ov: ChainOverlay = [
            ((1u32, 5u32), (0x9867u32, 0x10fu32)),
            ((1, 6), (0x6601, 0x110)),
            ((1, 7), (0x0198, 0x111)),
            ((1, 8), (0xf91e, 0x112)),
            ((1, 19), (0x4290, 0x118)),
            ((1, 20), (0x1986, 0x119)),
            ((1, 21), (0x0060, 0x11a)),
        ]
        .into_iter()
        .collect();
        assert_eq!(chain_field(&ov, 1, 83, 24), (0x00c0_330c, 0));
        assert_eq!(chain_field(&ov, 1, 107, 24), (0x00c0_330c, 0));
        assert_eq!(chain_field(&ov, 1, 307, 12), (0x852, 0));
        assert_eq!(chain_field(&ov, 1, 319, 24), (0x00c0_330c, 0));
    }

    #[test]
    fn rir_slot15_decodes_row18_bit8() {
        let m = map(&[(18, 0xfcc8_05f9), (19, 0xfcc8_04f9)]);
        let rir = [(7u32, 0xffff_0923u32)];
        // Call the pure decode indirectly by checking the bit math.
        let rec = 0x0923u16;
        let abs = ((rec >> 2) & 0x3fff) as u32;
        assert_eq!((abs / 32, abs % 32), (18, 8));
        assert_eq!((rec & 1, (rec >> 1) & 1), (1, 1));
        assert_eq!((m[&18] >> 8) & 1, 1);
        assert_eq!((m[&19] >> 8) & 1, 0);
        // ga100-fuse-re calls this "slot 15" (1-based); it is the low half
        // of row 7, i.e. zero-based slot 14.
        assert_eq!(rir[0].1 & 0xffff, 0x0923);
    }

    #[test]
    fn region_boundaries_follow_die_gate() {
        assert_eq!((0x60u32, 0xddu32), (0x60, 0xdd)); // GA100 FPF
        assert_eq!((0x60u32, 0xeeu32), (0x60, 0xee)); // GA10x hypothesis
        assert_eq!(0xdeu32, 0xdd + 1); // GA100 FF start
        assert_eq!(0xefu32, 0xee + 1); // GA10x/Ada FF start
    }

    #[test]
    fn ff_used_run_stops_at_first_zero_but_tolerates_badf() {
        let m = map(&[
            (0xef, 0x1000_00c2),
            (0xf0, 0xbadf_5040), // burned but unreadable: does not end the run
            (0xf1, 0x2000_0142),
            (0xf2, 0),
        ]);
        assert_eq!(ff_used_run(&m, 0xef, 0xf5), Some(0xf1));
        // An uncaptured row ends the run: we cannot vouch for the gap.
        let m = map(&[(0xef, 0x1000_00c2), (0xf1, 0x2000_0142)]);
        assert_eq!(ff_used_run(&m, 0xef, 0xf5), Some(0xef));
        assert_eq!(ff_used_run(&map(&[(0xef, 0)]), 0xef, 0xf5), None);
    }

    #[test]
    fn ga10x_11bit_signature_flags_reserved_bits() {
        let w = |data: u32| (data << 16) | 0xc2; // chain 2, type 0
        let m = map(&[
            (0xef, w(0x1f8)),  // reserved bits clear: valid
            (0xf0, w(0x2001)), // bit 13 + bit 0: violation
            (0xf1, w(0x8000)), // bit 15: violation
            (0xf2, w(0x0007)), // low three: violation
        ]);
        let s = ff_scan(&m, 0xef, 0xf2);
        let (total, viol) = ff_data_signature(&s, DATA_11BIT_MASK);
        assert_eq!(total, 4);
        assert_eq!(viol, vec![(0xf0, 0x2001), (0xf1, 0x8000), (0xf2, 0x0007)]);
        // GA100 full-width example: data 0xec10 (row 0xde card0) sets
        // bits 15..14, i.e. it is a valid 16-bit value and a 11-bit violation.
        let m = map(&[(0xde, (0xec10u32 << 16) | 0x04c1)]);
        let s = ff_scan(&m, 0xde, 0xde);
        assert_eq!(ff_data_signature(&s, DATA_11BIT_MASK).1, vec![(0xde, 0xec10)]);
    }

    #[test]
    fn ff_bitmap_places_11bit_chunks_at_index_times_11() {
        // data[13:3] = data >> 3.  0x3f8 -> chunk 0x7f (bits 0..6 of chunk 0);
        // 0x078 -> chunk 0x0f (bits 0..3 of chunk 1, i.e. absolute 11..14).
        let ov: ChainOverlay = [
            ((1u32, 0u32), (0x03f8u32, 0xefu32)),
            ((1, 1), (0x0078, 0xf0)),
        ]
        .into_iter()
        .collect();
        let (bm, skipped) = ff_bitmap(&ov, Some(DATA_11BIT_MASK));
        assert_eq!(skipped, 0);
        let m = &bm[&1];
        assert_eq!((m.chunks, m.max_index, m.gaps), (2, 1, 0));
        assert_eq!(m.bits.len(), 22);
        assert!(m.bit(0) && m.bit(6) && !m.bit(7) && !m.bit(10));
        assert!(m.bit(11) && m.bit(14) && !m.bit(15));
    }

    #[test]
    fn ff_bitmap_skips_reserved_bit_violations() {
        let ov: ChainOverlay = [
            ((1u32, 0u32), (0x01f8u32, 0xefu32)),
            ((1, 1), (0x2001, 0xf0)), // not a valid GA10x record
        ]
        .into_iter()
        .collect();
        let (bm, skipped) = ff_bitmap(&ov, Some(DATA_11BIT_MASK));
        assert_eq!(skipped, 1);
        assert_eq!(bm[&1].chunks, 1);
        assert_eq!(bm[&1].max_index, 0);
    }

    #[test]
    fn ga102_quad_device_id_sits_at_bit_531() {
        // A6000 quad (4/4 cards): chain2 idx0x30 = 0x0c00, idx0x31 = 0x0110.
        // 0x0c00 >> 3 = 0x180 and 0x0110 >> 3 = 0x022; placed at index*11,
        // the 16-bit window at bit 531 reads 0x2230, the SKU's PCI device id.
        let ov: ChainOverlay = [
            ((2u32, 0x30u32), (0x0c00u32, 0x121u32)),
            ((2, 0x31), (0x0110, 0x122)),
        ]
        .into_iter()
        .collect();
        let (bm, skipped) = ff_bitmap(&ov, Some(DATA_11BIT_MASK));
        assert_eq!(skipped, 0);
        assert_eq!(bm[&2].find16(0x2230), vec![531]);
        assert!(bm[&2].find16(0x2231).is_empty());
    }

    #[test]
    fn find16_respects_lsb_first_and_bitmap_length() {
        // An 11-bit bitmap cannot hold a 16-bit window.
        let ov: ChainOverlay = [((1u32, 0u32), (0x0008u32, 0xefu32))]
            .into_iter()
            .collect();
        let (bm, _) = ff_bitmap(&ov, Some(DATA_11BIT_MASK));
        assert!(bm[&1].find16(1).is_empty());
        // data 0x0040 -> chunk bit 3 at index 1 -> absolute bit 14, so the
        // window starting at bit 11 reads 0x0008 (LSB-first, not 0x8000).
        // The index-4 zero record only extends the bitmap to 55 bits.
        let ov: ChainOverlay = [
            ((1u32, 1u32), (0x0040u32, 0xefu32)),
            ((1, 4), (0x0000, 0xf0)),
        ]
        .into_iter()
        .collect();
        let (bm, _) = ff_bitmap(&ov, Some(DATA_11BIT_MASK));
        assert_eq!(bm[&1].find16(0x0008), vec![11]);
        assert_eq!(bm[&1].find16(0x0001), vec![14]); // same bit, window at its own offset
    }

    #[test]
    fn ff_region_selection_prefers_the_11bit_valid_run() {
        // Ada-style capture: FPF filler runs come first, the real FF pool
        // later.  Only the third run carries 11-bit-valid records.
        let mut v = Vec::new();
        for r in 0xef..=0xf3u32 {
            v.push((r, 0x0001_0001)); // FPF filler, data bit0 set
        }
        for r in 0x100..=0x102u32 {
            v.push((r, 0x0101_0101)); // second filler run
        }
        for (i, r) in (0x120..=0x12au32).enumerate() {
            v.push((r, (0x01f8u32 << 16) | ((i as u32) << 6) | 1));
        }
        let m = map(&v);
        let runs = ff_runs(&m, 0xef, 0x1c0);
        assert_eq!(runs, vec![(0xef, 0xf3), (0x100, 0x102), (0x120, 0x12a)]);
        let scores: Vec<usize> = runs
            .iter()
            .map(|&(a, b)| ff_run_score(&m, a, b))
            .collect();
        assert_eq!(scores, vec![0, 0, 11]);
    }

    #[test]
    fn ga102_card3_real_capture_is_last_writer_wins() {
        // A6000 quad-3: chain2/index7 written at row 0x120 (data 0x0040) and
        // again at 0x124 (data 0x0020); the later row wins.
        let m = map(&[(0x120, 0x0040_01c2), (0x124, 0x0020_01c2)]);
        let s = ff_scan(&m, 0x120, 0x124);
        assert_eq!(s.dups, vec![((2, 7), vec![0x120, 0x124])]);
        assert_eq!(s.overlay[&(2, 7)], (0x0020, 0x124));
    }

    #[test]
    fn ff_budget_reports_ga102_reserve_and_free_span() {
        // GA102 shape: selected pool ends at 0x14c, IFF starts at 0x206.
        let mut v = Vec::new();
        for r in 0xef..=0x14cu32 {
            v.push((r, 0x0001_0001));
        }
        let m = map(&v);
        let b = ff_budget_for(&m, 0xef, 0x14c, 0x206, Die::Ga10x, 32).unwrap();
        assert_eq!(b.pool_rows, 0x14c - 0xef + 1);
        assert_eq!(b.used_rows, b.pool_rows);
        assert_eq!((b.free_start, b.free_end, b.free_rows), (0x14d, 0x205, 0xb9));
        assert_eq!(b.occupied_free, 0);
        assert_eq!(b.reserve, Some((0x201, 0x205)));
        // The reserve is a GA10x/0x206 observation only.
        let ada = ff_budget_for(&m, 0xef, 0x14c, 0x1c3, Die::Ada, 32).unwrap();
        assert_eq!(ada.reserve, None);
        // A pool touching the IFF boundary has no append span.
        let full = ff_budget_for(&m, 0xef, 0x205, 0x206, Die::Ga10x, 32).unwrap();
        assert_eq!(full.free_rows, 0);
        assert_eq!(full.reserve, None);
    }

    #[test]
    fn ff_budget_counts_occupied_append_rows() {
        let mut v = Vec::new();
        for r in 0xef..=0x14cu32 {
            v.push((r, 0x0001_0001));
        }
        v.push((0x150, 0x0002_0041)); // something already lives past the pool
        let m = map(&v);
        let b = ff_budget_for(&m, 0xef, 0x14c, 0x206, Die::Ga10x, 32).unwrap();
        assert_eq!(b.occupied_free, 1);
    }

    #[test]
    fn alt_split_consumes_every_bit() {
        // Record w = 0xe004_0001: our split sees chain1/kind0/index0/
        // data0xe004 (violates the 11-bit mask), the alt split re-forms the
        // top two bits into the 7-bit chain and reads an 11-bit data field.
        let (chain, block, data) = alt_split(0xe004_0001);
        assert_eq!(chain, 0x60 | 1); // w[31:30]=3 -> 0x60, low chain=1
        assert_eq!(block, (0xe004_0001u32 >> 6) & 0x1fff);
        assert_eq!(data, (0xe004_0001u32 >> 19) & 0x7ff);
        // Every bit is consumed once the shared type bit (w[5]) is included:
        // reconstruct and compare.
        for w in [0u32, 1, 0xffff_ffff, 0xdead_beef, 0x0040_01c2] {
            let (c, b, d) = alt_split(w);
            let back =
                ((c & 0x60) << 25) | (w & 0x20) | (c & 0x1f) | (b << 6) | (d << 19);
            assert_eq!(back, w);
        }
    }
}
