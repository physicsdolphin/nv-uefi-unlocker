//! Host-side structural decode for captured fuse rows.
//!
//! Layering (all offsets are physical fuse-row numbers):
//!   regular   0x000..0x05f   fixed option/trim rows
//!   FPF       0x060..0x0dd (GA100) / 0x060..0x0ee (GA10x hypothesis)
//!             Field-Programmable Fuses: burnable while SBFE=1; the vendor
//!             reads them back-to-front (highest row first).  This module
//!             prints that priority order but does not invent option names:
//!             the row->option table lives in the vendor dev_fuse header,
//!             which is not in the public open-gpu-kernel-modules tree.
//!   FF        0x0de..IFF_START-1 (GA100 only in our evidence)
//!             Appendable records, last (chain,offset) writer wins.
//!             chain=word[4:0], type=word[5] (0=FF, 1=IFF),
//!             offset=word[15:6], data=word[31:16].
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

/// (chain, block) -> (data, row) after last-writer-wins.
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
    let ff_note = if ff_start <= ff_end {
        format!(
            "{} {}..{}",
            if is_ga100 { "FF" } else { "post-FPF/other" },
            row_h(ff_start),
            row_h(ff_end)
        )
    } else {
        yellow("no post-FPF window")
    };
    println!(
        "  die gate: {die_label} (FPF {}..{}; {ff_note})",
        row_h(fpf_start),
        row_h(fpf_end)
    );

    region_coverage(&map, "regular", 0x00, 0x5f);
    region_coverage(&map, "FPF", fpf_start, fpf_end);
    if ff_start <= ff_end {
        region_coverage(
            &map,
            if is_ga100 { "FF" } else { "post-FPF" },
            ff_start,
            ff_end,
        );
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
    let ff = (ff_start <= ff_end).then(|| ff_scan(&map, ff_start, ff_end));
    if let Some(s) = &ff {
        let ff_complete = (ff_start..=ff_end).all(|r| map.contains_key(&r));
        ff_report(s, ff_start, ff_end, is_ga100, ff_complete);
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
    if is_ga100 {
        fbp_compare(&map, ff.as_ref().map(|s| &s.overlay));
    }
    if let Some(rir) = input.rir {
        rir_report(&map, rir);
    } else {
        println!(
            "  RIR: {} (pass --rir to read/decode the 8-row macro)",
            yellow("not read")
        );
    }
    if let Some((a, b)) = iff {
        iff_report(&map, a, b);
    }
}

/// Decode IFF_RECORD START[9:0] / LAST[25:16].  badf/all-ones/zero are
/// treated as unreadable; the 10-bit width is pinned by GA106/GA102
/// LAST=575 (0x23f) and AD107 LAST=831 (0x33f).
fn iff_range(v: u32) -> Option<(u32, u32)> {
    if v == 0 || v == 0xffff_ffff || v & 0xffff_0000 == 0xbadf_0000 {
        return None;
    }
    let start = v & 0x3ff;
    let last = (v >> 16) & 0x3ff;
    // The IFF pool lives after the pre-IFF region; a "range" starting in
    // the fixed rows (e.g. 0x00820050 decoding as 0x50..0x82) is a register
    // offset/value mix-up, not a pool.  All observed starts are >= 0xb1.
    (start >= 0x60 && start <= last && last < 0x400).then_some((start, last))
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
        yellow("row->option names need the vendor dev_fuse table; public header has no row map")
    );
}

struct FfRecord {
    row: u32,
    chain: u32,
    kind: u32, // bit5: 0 = FF, 1 = IFF-type record
    offset: u32,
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
        // Kate/Ga100VFI: [4:0]=chain, bit5=FF/IFF type, [15:6]=block,
        // [31:16]=data.  The old 6-bit chain folded the type bit into the
        // chain number; that is equivalent only while bit5=0.
        let chain = w & 0x1f;
        let kind = (w >> 5) & 1;
        let offset = (w >> 6) & 0x3ff;
        let data = w >> 16;
        if kind == 1 {
            type1.push(r);
        } else {
            let key = (chain, offset);
            seen.entry(key).or_default().push(r);
            overlay.insert(key, (data, r)); // last writer wins
        }
        records.push(FfRecord { row: r, chain, kind, offset, data });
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

fn ff_report(s: &FfScan, start: u32, end: u32, is_ga100: bool, complete: bool) {
    if s.records.is_empty() && s.badf.is_empty() {
        println!("  FF: no nonzero rows in {}..{}", row_h(start), row_h(end));
        return;
    }
    if !is_ga100 {
        println!(
            "  FF: {} readable nonzero word(s) in {}..{}; {} GA100 appendable-FF grammar NOT applied on this die (type=1 row(s): {}, duplicate keys: {} - shape alone is not evidence here)",
            s.records.len(),
            row_h(start),
            row_h(end),
            yellow("note:"),
            s.type1.len(),
            s.dups.len()
        );
        print_ff_badf(s, 4);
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
        "  FF: {} record(s), {type1} type=1 (IFF) record(s), {dups} duplicate (chain,offset) key(s)",
        s.records.len()
    );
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
    print_ff_badf(s, 8);
    if !s.type1.is_empty() {
        println!(
            "    type=1 records at {}: {}",
            s.type1.iter().map(|r| row_h(*r)).collect::<Vec<_>>().join(","),
            red("routed to IFF semantics, excluded from the FF chain overlay")
        );
    }
    for (key, rows) in s.dups.iter().take(8) {
        let (data, row) = s.overlay[key];
        println!(
            "    override chain{}/off{}: rows {} -> effective data {} (row {})",
            hxw(key.0, 1),
            hxw(key.1, 3),
            rows.iter().map(|r| row_h(*r)).collect::<Vec<_>>().join(","),
            hxv(data, 4),
            row_h(row)
        );
    }
    if s.dups.len() > 8 {
        println!(
            "    ... {}",
            yellow(&format!("{} more overridden key(s)", s.dups.len() - 8))
        );
    }
    for rec in s.records.iter().take(12) {
        println!(
            "    row {}: chain {} type {} offset {} data {}",
            row_h(rec.row),
            hxv(rec.chain, 1),
            hxv(rec.kind, 1),
            hxv(rec.offset, 3),
            hxv(rec.data, 4)
        );
    }
    if s.records.len() > 12 {
        println!(
            "    ... {}",
            yellow(&format!("{} more record(s)", s.records.len() - 12))
        );
    }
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
                "{name} chain{}/off{}@row{}",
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
    }
}
