use falcgen::{compo, decode, isa, scan};
use std::collections::BTreeMap;
use std::process::ExitCode;

fn usage() -> ! {
    eprintln!(
        "usage: falcgen dis <file> [--base <va>] [--crypt] [--all-offsets]\n       falcgen scan <file> --base <va> [--crypt] [--check <va>,<va>,...]\n       falcgen composite <file> --base <va> [--crypt] [--max-depth N] [--dump <file>]\n       falcgen lst-compare <file> <reference.lst> --base <va>\n       falcgen run <file> --base <va> [--trace] [--steps N] [--sig-len N] [--sig-hex XX..] [--break <pc>] [--no-stop-after-dma]\n       falcgen synth [--family tu102|tu11x|ga102|ad102] (--writes <addr>=<val>,... | --gate ss | --gate pivot [--writes ...] | --gate pivot-10w | --gate pivot-cycle --cycle-count N [--cycle-period P] [--cycle-phase S] [--cycle-base HEX] [--cycle-target HEX] | --gate six [--writes <addr>=<val>,... (1..=6)] | --gate six-direct [--writes ...] (tu102: v3 FF40 dispatch + the 3.0.0-beta plain-ret exit hop) | --gate restore (ga102, 46-write max-restore) | --gate bar1 --bar1-size <GiB> | --gate dive [--dive-hops N] (ad102 zero-write walk probe)) [--marker <hex>] [--golden <file>] [--out <file>]"
    );
    std::process::exit(2);
}

fn parse_num(s: &str) -> u64 {
    let s = s.trim();
    if let Some(h) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(h, 16).expect("hex number")
    } else {
        s.parse().expect("number")
    }
}

fn read_file(path: String) -> Vec<u8> {
    std::fs::read(&path).unwrap_or_else(|e| {
        eprintln!("falcgen: cannot read {path}: {e}");
        std::process::exit(1);
    })
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("synth") => cmd_synth(&args[1..]),
        Some("dis") => cmd_dis(&args[1..]),
        Some("scan") => cmd_scan(&args[1..]),
        Some("composite") => cmd_composite(&args[1..]),
        Some("lst-compare") => cmd_lst_compare(&args[1..]),
        Some("run") => cmd_run(&args[1..]),
        _ => usage(),
    }
    ExitCode::SUCCESS
}

/// Synthesize the V67 payload for a write chain (raw, or a named gate
/// preset) and optionally compare byte-for-byte against a golden image:
///   falcgen synth --family tu11x --gate ss
///   falcgen synth --family ad102 --gate bar1 --bar1-size 64
///   falcgen synth --writes 0x409650=0xffffffff,0x1fa828=0 --golden <file>
/// Writes without '=' are treated as addr=0. The golden file and the
/// payload never enter git (the asset discipline). With --out, a manifest
/// sidecar (<out>.manifest.txt) records the chain, preconditions and any
/// UNPROVEN flags; execution on hardware is a separately gated decision.
fn cmd_synth(args: &[String]) {
    let mut writes_s: Option<String> = None;
    let mut gate: Option<String> = None;
    let mut bar1_size: Option<u32> = None;
    let mut marker_arg: Option<u32> = None;
    let mut golden: Option<String> = None;
    let mut out: Option<String> = None;
    let mut family = "tu102".to_string();
    let mut cycle_count: Option<usize> = None;
    let mut dive_hops: Option<usize> = None;
    let mut cycle_period = 32u32;
    let mut cycle_phase = 0u32;
    let mut cycle_base = 0xC0DE_1000u32;
    let mut cycle_target = 0x1480u32;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--writes" => writes_s = Some(it.next().expect("--writes value").to_string()),
            "--gate" => gate = Some(it.next().expect("--gate value").to_string()),
            "--bar1-size" => {
                bar1_size = Some(parse_gib(it.next().expect("--bar1-size value")))
            }
            "--cycle-count" => {
                cycle_count = Some(parse_num(it.next().expect("--cycle-count value")) as usize)
            }
            "--dive-hops" => {
                dive_hops = Some(parse_num(it.next().expect("--dive-hops value")) as usize)
            }
            "--cycle-period" => {
                cycle_period = parse_num(it.next().expect("--cycle-period value")) as u32
            }
            "--cycle-phase" => {
                cycle_phase = parse_num(it.next().expect("--cycle-phase value")) as u32
            }
            "--cycle-base" => {
                cycle_base = parse_num(it.next().expect("--cycle-base value")) as u32
            }
            "--cycle-target" => {
                cycle_target = parse_num(it.next().expect("--cycle-target value")) as u32
            }
            "--marker" => {
                marker_arg = Some(parse_num(it.next().expect("--marker value")) as u32)
            }
            "--golden" => golden = Some(it.next().expect("--golden value").to_string()),
            "--out" => out = Some(it.next().expect("--out value").to_string()),
            "--family" => family = it.next().expect("--family value").to_string(),
            other => {
                eprintln!("falcgen synth: unknown argument '{other}'");
                std::process::exit(2);
            }
        }
    }
    if !falcgen::synth::FAMILIES.contains(&family.as_str()) {
        eprintln!(
            "falcgen synth: unknown family '{family}' ({})",
            falcgen::synth::FAMILIES.join("|")
        );
        std::process::exit(2);
    }
    if gate.is_some() && writes_s.is_some() && !matches!(gate.as_deref(), Some("pivot") | Some("six")) {
        eprintln!("falcgen synth: --gate and --writes are mutually exclusive (except --gate pivot, whose secondary pitches the writes parameterize, and --gate six, whose frame slots the writes fill)");
        std::process::exit(2);
    }

    // Resolve the write chain: a named gate preset or the raw --writes list.
    // `proven` tracks the evidence level reported in the manifest: presets
    // reproduce pinned tables; a raw chain is novel until hardware-proven.
    let mut proven = gate.is_some();
    let gate_desc: String;
    let writes: Vec<(u32, u32)> = match gate.as_deref() {
        Some("ss") => {
            gate_desc = "ss (stock per-family unlock chain)".to_string();
            falcgen::synth::preset_ss(&family).expect("ss preset exists for every family")
        }
        Some("pivot-10w") => {
            if family != "tu102" {
                eprintln!("falcgen synth: --gate pivot-10w is tu102-only (the field-proven no-close chain)");
                std::process::exit(2);
            }
            gate_desc = "pivot-10w (FIELD-PROVEN 10-write NO-CLOSE chain: SS1 arm + WPR2 HI clear/LO restore-cold + SEC2 unprotect x2 + five SW_SCRATCH depth markers, NO relock tail; the bytes both driver stacks accepted on the TU106 bench 2026-11-30, sha 2036fd08)".to_string();
            falcgen::synth::PIVOT_TENW_NOCLOSE.to_vec()
        }
        Some("pivot-cycle") => {
            if family != "tu102" && family != "ga102" {
                eprintln!("falcgen synth: --gate pivot-cycle is tu102|ga102-only (the depth validator rides each family's pivot pitch grid)");
                std::process::exit(2);
            }
            let n = cycle_count.unwrap_or_else(|| {
                if family == "ga102" {
                    eprintln!("falcgen synth: --gate pivot-cycle requires --cycle-count <N> (3..=59 for ga102; FIELD-PROVEN - depth59 delivered 59/59 on GA106, WITNESS 0xc0de2019 = the exact full-traversal value)");
                } else {
                    eprintln!("falcgen synth: --gate pivot-cycle requires --cycle-count <N> (11..=328; FIELD-proven to the 328 geometric bound, attempt10)");
                }
                std::process::exit(2);
            });
            if cycle_period < 2 {
                eprintln!("falcgen synth: --cycle-period must be >= 2 (a period-2 death only narrows the position to odd/even)");
                std::process::exit(2);
            }
            gate_desc = if family == "ga102" {
                format!(
                    "pivot-cycle ga102 (DEPTH VALIDATOR on the base-pivot grid: {n} writes - the PLM flip in-window, then {} cycle writes to 0x{cycle_target:x} <- 0x{cycle_base:x}+((j+{cycle_phase}) mod {cycle_period}); full traversal reads back 0x{:x}, a mid-chain death leaves the last-write residue (re-run at --cycle-phase {half} to CRT-localize); FIELD-PROVEN - attempt B6: depth59 delivered 59/59, WITNESS 0xc0de2019)",
                    n - 1,
                    falcgen::synth::ga102_pivot_cycle_expected(n, cycle_period, cycle_phase, cycle_base),
                    half = cycle_period / 2,
                )
            } else {
                format!(
                    "pivot-cycle (DEPTH VALIDATOR: {n} writes - the field-proven no-close prefix in slots 1-10, then {} cycle writes to 0x{cycle_target:x} <- 0x{cycle_base:x}+((j+{cycle_phase}) mod {cycle_period}); full traversal reads back 0x{:x}, a mid-chain death leaves the last-write residue (re-run at --cycle-phase {half} to CRT-localize)",
                    n - 10,
                    falcgen::synth::pivot_cycle_expected(n, cycle_period, cycle_phase, cycle_base),
                    half = cycle_period / 2,
                )
            };
            if family == "ga102" {
                falcgen::synth::ga102_pivot_cycle_writes(n, cycle_period, cycle_phase, cycle_base, cycle_target)
            } else {
                falcgen::synth::pivot_cycle_writes(n, cycle_period, cycle_phase, cycle_base, cycle_target)
            }
        }
        Some("pivot") => {
            match family.as_str() {
                "tu102" => {
                    gate_desc = "pivot (FIELD-PROVEN stockflow multi-write chain: fill=0xCBD, pop-r0-r6 pivot to the 0xC100 secondary stack, pitch grid to 328 writes; unlocked the TU106 bench 2026-11-30, depth-150/328 both completed on silicon)".to_string();
                }
                "ga102" => {
                    gate_desc = "pivot (GA102 base-pivot lane, FIELD-PROVEN on GA106 2026-11-30: the bendy2/90HX-stockflow chain + the -0x1344 popper pivot to the secondary grid @0xE074; capacity 59; attempt B6 depth59 delivered 59/59 with WITNESS 0xc0de2019 = the exact full-traversal value - the landing-height question closed; the B2/B4 canary zeros were the post-walk erase race, not non-delivery)".to_string();
                }
                other => {
                    eprintln!("falcgen synth: --gate pivot is not available for family '{other}' (tu102 field-proven to 328; ga102 to 59; tu11x census-closed: no mov-sp carrier, no big-imm hop, every negative-imm net stride odd - docs/pivot-research.md; ad102 five walls incl. the silicon alignment wall)");
                    std::process::exit(2);
                }
            }
            // --writes (when given) parameterizes the secondary-stack pitches
            match writes_s {
                Some(s) => s
                    .split(',')
                    .filter(|x| !x.is_empty())
                    .map(|w| {
                        let (a, v) = w.split_once('=').unwrap_or((w, "0"));
                        (
                            u32::from_str_radix(a.trim().trim_start_matches("0x"), 16)
                                .expect("addr"),
                            u32::from_str_radix(v.trim().trim_start_matches("0x"), 16)
                                .unwrap_or(0),
                        )
                    })
                    .collect(),
                None => Vec::new(),
            }
        }
        Some("six-direct") => {
            if family != "tu102" {
                eprintln!("falcgen synth: --gate six-direct is tu102-only (the merged v3-dispatch + plain-ret-hop variant)");
                std::process::exit(2);
            }
            let six_writes = match writes_s {
                Some(s) => s
                    .split(',')
                    .filter(|x| !x.is_empty())
                    .map(|w| {
                        let (a, v) = w.split_once('=').unwrap_or((w, "0"));
                        (
                            u32::from_str_radix(a.trim().trim_start_matches("0x"), 16)
                                .expect("addr"),
                            u32::from_str_radix(v.trim().trim_start_matches("0x"), 16)
                                .unwrap_or(0),
                        )
                    })
                    .collect::<Vec<(u32, u32)>>(),
                None => {
                    falcgen::synth::preset_ss("tu102").expect("ss preset exists for tu102")
                }
            };
            if six_writes.is_empty() || six_writes.len() > falcgen::synth::SIX_MAX_WRITES {
                eprintln!(
                    "falcgen synth: --gate six-direct takes 1..={} writes (got {})",
                    falcgen::synth::SIX_MAX_WRITES,
                    six_writes.len()
                );
                std::process::exit(2);
            }
            gate_desc = "six-direct tu102 (MERGED repair 2026-12-01: the v3 $r2@FF40 dispatch contract - silicon-anchored by the green stockflow 10w, fixing the FF38 small-WPR shift that field-failed attempts 12-14 - with the gpu-unlock 3.0.0-beta plain-ret exit hop swapped in: frame-6 pc = 0x802F plain ret, planted word @0xF9E0 = 0x7EA4, sp lands 0xFFE4; both public TU102 six-write derivations contribute one half each; FIELD-FALSIFIED on the TU106 bench same day, rounds #1/#2: zero-write evidence (POST/HANDOFF PLM stayed 0xffffff8f/badf) + never-halt, docs/evidence/tu106-six-direct-falsified-1201/; combined with attempts 12-14 (FF38 engaged write-1 into a garbage fuse row then spun at 0x6521), BOTH public TU102 six-write bases are falsified - the direct-entry dispatch contract on the small-WPR surface is neither FF38-$r3 nor FF40-$r2+plain-ret-hop, A/V slot alignment unsolved; the pivot grammar (10w/328, field-proven) remains the only working TU102 chain; kept for the pending six-recipes-ctrl control-word probe only)".to_string();
            proven = false;
            six_writes
        }
        Some("six") => {
            if !matches!(family.as_str(), "tu102" | "tu11x" | "ga102" | "ad102") {
                eprintln!("falcgen synth: --gate six is tu102|tu11x|ga102|ad102-only (the recipes.c direct-entry grammar)");
                std::process::exit(2);
            }
            let six_writes = match writes_s {
                Some(s) => s
                    .split(',')
                    .filter(|x| !x.is_empty())
                    .map(|w| {
                        let (a, v) = w.split_once('=').unwrap_or((w, "0"));
                        (
                            u32::from_str_radix(a.trim().trim_start_matches("0x"), 16)
                                .expect("addr"),
                            u32::from_str_radix(v.trim().trim_start_matches("0x"), 16)
                                .unwrap_or(0),
                        )
                    })
                    .collect::<Vec<(u32, u32)>>(),
                None => {
                    falcgen::synth::preset_ss(&family).expect("ss preset exists for tu102|tu11x|ga102|ad102")
                }
            };
            if six_writes.is_empty() || six_writes.len() > falcgen::synth::SIX_MAX_WRITES {
                eprintln!(
                    "falcgen synth: --gate six takes 1..={} writes (got {}; shorter chains pad by repeating the last entry - the kmod batching semantic)",
                    falcgen::synth::SIX_MAX_WRITES,
                    six_writes.len()
                );
                std::process::exit(2);
            }
            gate_desc = match family.as_str() {
                "tu102" => "six tu102 (recipes.c direct-entry grammar - FIELD-FAILED on the TU106 bench attempts 12-14: the small-WPR meta surface needs adaptation the published chain lacks; the stockflow --gate pivot carries 6 writes field-proven 2026-11-30 attempt14 - use that for real work; the six-recipes-ctrl control-word experiment pending)".to_string(),
                "tu11x" => "six tu11x (recipes.c direct-entry grammar on the TU102 v3 dispatch contract, exit swapped to the TU116 twin 0x7e9a: body 0x10b9 / shuffle 0x1f89 / cleanup 0x1bdc / writer tail 0x10ff all shape-verified on TU116_sec_plain 2026-11-30; the TU116 exit reads its cleanup argument from the planted stack word [sp+8]=3; capacity exactly 6, padded by repeating the last entry; FIELD-UNPROVEN - replay-green on TU116_image_dbg+sec_plain, no TU11x silicon round yet)".to_string(),
                "ga102" => "six ga102 (recipes.c direct-entry grammar: the stock $r3-form epilogue pop delivers write-1, the writer body re-entered at its canary-save prologue carries A/V in r0/r1, and the writer tail self-delivers the next frame at a 0x18 stride; capacity exactly 6, padded by repeating the last entry; FIELD-PROVEN on GA106 2026-11-30 - canary-pre a=0xc0de00a5 b=0xc0de00a4 = 6/6 delivered, attempt B5; the loader's canary registers are the witness registers 0x1480/0x1484)".to_string(),
                _ => "six ad102 (AD10x cycle grammar at pitch 0x24: token 0x33FC / V-popper 0x21B2 / form 0x7A02 / writer 0x256F tail 0x25C4, canary 0x5F50; capacity exactly 6; FIELD-PROVEN on AD107 10de:28e0 (G614JV 4060L) 2026-11-30 first shot - SEC2 mailbox0=0x67b00001 = full six-write walk + marker publish + clean exit, and pre-FLR WITNESS 0x1480/0x1484/0x1488 = 0xc0de0103/04/05 = the delivered chain tail; docs/evidence/ad107-28e0/; family-portable: the assets and grammar are the AD102 extraction, the die is AD107)".to_string(),
            };
            proven = !matches!(family.as_str(), "tu102" | "tu11x");
            six_writes
        }
        Some("restore") => {
            if family != "ga102" {
                eprintln!("falcgen synth: --gate restore is ga102-only (the cold-value table is the 10de:2504 B1 sample - other cards regenerate from their own SAMPLE output)");
                std::process::exit(2);
            }
            if writes_s.is_some() {
                eprintln!("falcgen synth: --gate restore takes no --writes (the chain is the curated cold-restore preset)");
                std::process::exit(2);
            }
            let restore_writes = falcgen::synth::preset_restore_ga102();
            proven = false;
            gate_desc = "restore-ga102 (the maximal-restore chain for the no-FLR handoff: 44 cold-sample restores from the bench card's own B1 SAMPLE - every PL0-readable register except the unlock triad (FEAT_PLM/SS0/SS1) and the dynamic/ro regs - plus the WPR2 teardown tail (HI clear + LO restore-cold, the GA106 cold values) and one 0x1480 chain witness; the fuse-window path is PLM-immune so door state cannot block the restores; FIELD-UNPROVEN - this is the experiment)".to_string();
            restore_writes
        }
        Some("bar1") => {
            if family != "ad102" {
                eprintln!("falcgen synth: the bar1 gate is AD102-only (the CYA/CFG SEC2 construction has no other-family evidence)");
                std::process::exit(2);
            }
            let gib = bar1_size.unwrap_or_else(|| {
                eprintln!("falcgen synth: --gate bar1 requires --bar1-size <GiB> (2^n, 16..1024)");
                std::process::exit(2);
            });
            let (w, is_proven) = falcgen::synth::preset_bar1(gib).unwrap_or_else(|| {
                eprintln!(
                    "falcgen synth: --bar1-size {gib} is not a 2^n GiB size in 16..1024 (the 64MiB<<i size-table domain)"
                );
                std::process::exit(2);
            });
            proven = is_proven;
            gate_desc = format!(
                "bar1 size {gib} GiB ({})",
                if is_proven {
                    "PROVEN — byte-verified against the gpu-unlock-bar1 eight-card artifact"
                } else {
                    "UNPROVEN — 2^n-table construction, simulation-validated only"
                }
            );
            w
        }
        Some("dive") => {
            if family != "ad102" {
                eprintln!("falcgen synth: the dive gate is AD102-only (the -0x57 popper ladder exists only in the AD102 booter census)");
                std::process::exit(2);
            }
            let hops = dive_hops.unwrap_or(457);
            let land = 0xFF59u32 - 0x23 * (hops as u32 - 1);
            gate_desc = format!(
                "dive (zero-write walk-health probe: {hops} ladder hops, final landing {land:#06x}; FIELD-UNPROVEN - replay-green, bench pending; the marker in mailbox 0 with zero PRI writes is the pass readback)"
            );
            Vec::new()
        }
        Some(other) => {
            eprintln!("falcgen synth: unknown gate '{other}' (ss|pivot|pivot-10w|pivot-cycle|bar1|dive)");
            std::process::exit(2);
        }
        None => {
            gate_desc = "custom write chain (operands unproven on hardware)".to_string();
            proven = false;
            writes_s
                .unwrap_or_default()
                .split(',')
                .filter(|s| !s.is_empty())
                .map(|w| {
                    let (a, v) = w.split_once('=').unwrap_or((w, "0"));
                    (
                        u32::from_str_radix(a.trim().trim_start_matches("0x"), 16).expect("addr"),
                        u32::from_str_radix(v.trim().trim_start_matches("0x"), 16).unwrap_or(0),
                    )
                })
                .collect()
        }
    };

    // Marker: only the AD102 payload carries a mailbox marker; the other
    // families' verdicts are PLM-flip / readback-only. The bar1 gate
    // defaults to its own marker (0x67b00004, the eight-card artifact).
    let marker = match (marker_arg, family.as_str()) {
        (Some(m), "ad102") if !matches!(gate.as_deref(), Some("six") | Some("dive")) => m,
        (Some(_), "ad102") => {
            eprintln!("falcgen synth: --marker does not apply to --gate six/dive (their completion markers are structural: six publishes the stock 0x67b00001, dive is zero-write)");
            std::process::exit(2);
        }
        (Some(_), _) => {
            eprintln!("falcgen synth: --marker only applies to ad102 (the only payload with a mailbox marker)");
            std::process::exit(2);
        }
        (None, "ad102") if gate.as_deref() == Some("bar1") => falcgen::synth::MARKER_AD102_BAR1,
        (None, "ad102") => falcgen::synth::MARKER_AD102,
        (None, _) => 0,
    };

    if writes.is_empty() && !matches!(gate.as_deref(), Some("pivot") | Some("dive")) {
        eprintln!("falcgen synth: the write chain must not be empty");
        std::process::exit(2);
    }
    let budget = falcgen::synth::write_budget(&family);
    if !matches!(
        gate.as_deref(),
        Some("pivot")
            | Some("pivot-10w")
            | Some("pivot-cycle")
            | Some("six")
            | Some("restore")
            | Some("dive")
    ) && writes.len() > budget
    {
        eprintln!(
            "falcgen synth: {} writes exceed the {family} budget of {budget}\nper-family frame budget (chain frames between chain_base and tail_base / put-list capacity):\n{}\na larger chain needs frame relocation (the pivot pitch grid, tu102 field-proven to 328) — see docs/gate-inventory.md",
            writes.len(),
            falcgen::synth::budget_table()
        );
        std::process::exit(2);
    }

    let geo = falcgen::synth::Geometry::tu102();
    let payload = match family.as_str() {
        "tu102" if gate.as_deref() == Some("pivot-10w") => falcgen::synth::synth_pivot_10w_noclose(),
        "tu102" if gate.as_deref() == Some("pivot-cycle") => {
            falcgen::synth::synth_pivot_writes(&writes)
        }
        "tu102" if gate.as_deref() == Some("pivot") => {
            if writes.is_empty() {
                falcgen::synth::synth_pivot()
            } else {
                falcgen::synth::synth_pivot_writes(&writes)
            }
        }
        "ga102" if gate.as_deref() == Some("pivot-cycle") => {
            falcgen::synth::synth_ga102_pivot(&writes)
        }
        "ga102" if gate.as_deref() == Some("restore") => {
            falcgen::synth::synth_ga102_pivot(&writes)
        }
        "ga102" if gate.as_deref() == Some("pivot") => {
            if writes.is_empty() {
                falcgen::synth::synth_ga102(&[(0x823804, 0xffff_ffff)])
            } else if writes.len() <= 2 {
                falcgen::synth::synth_ga102_writes(&writes)
            } else {
                falcgen::synth::synth_ga102_pivot(&writes)
            }
        }
        "tu102" | "tu11x" | "ga102" | "ad102" if gate.as_deref() == Some("six") => {
            falcgen::synth::synth_six(family.as_str(), &writes)
        }
        "tu102" if gate.as_deref() == Some("six-direct") => {
            falcgen::synth::synth_six_tu102_direct(&writes)
        }
        "ad102" if gate.as_deref() == Some("dive") => {
            falcgen::synth::synth_ad102_dive(dive_hops.unwrap_or(457))
        }
        "tu102" => falcgen::synth::synth(&writes, &geo),
        "tu11x" => falcgen::synth::synth(&writes, &falcgen::synth::Geometry::tu11x()),
        "ga102" => falcgen::synth::synth_ga102(&writes),
        "ad102" => falcgen::synth::synth_ad102(&writes, marker),
        _ => unreachable!("family validated above"),
    };
    let got = falcgen::synth::sha256_hex(&payload);
    println!("payload: {} bytes, sha256 {}", payload.len(), got);
    if let Some(path) = out {
        std::fs::write(&path, &payload).expect("write payload");
        let manifest = manifest_text(&family, &gate_desc, &writes, marker, proven, &got);
        let manifest_path = format!("{path}.manifest.txt");
        std::fs::write(&manifest_path, &manifest).expect("write manifest");
        println!("manifest: {manifest_path}");
    }
    if let Some(path) = golden {
        let want = std::fs::read(&path).expect("read golden");
        let want_hex = falcgen::synth::sha256_hex(&want);
        println!("golden:  {} bytes, sha256 {}", want.len(), want_hex);
        if payload.len() == want.len() && payload == want {
            println!("BYTE-IDENTICAL ✓");
        } else {
            let mut diffs = 0usize;
            for i in 0..payload.len().min(want.len()) {
                if payload[i] != want[i] {
                    diffs += 1;
                    if diffs <= 8 {
                        println!("  diff @ {i:#x} (dmem {:#x}): ours {:02x} want {:02x}",
                            i as u32 + geo.copy_base, payload[i], want[i]);
                    }
                }
            }
            println!("{diffs} differing bytes (showing first 8)");
            std::process::exit(1);
        }
    }
}

fn parse_gib(s: &str) -> u32 {
    let t = s
        .trim()
        .trim_end_matches("iB")
        .trim_end_matches("ib")
        .trim_end_matches(['G', 'g']);
    parse_num(t) as u32
}

/// The manifest sidecar: write chain, verdict preconditions and evidence
/// level. English only (the runtime-output convention).
fn manifest_text(
    family: &str,
    gate_desc: &str,
    writes: &[(u32, u32)],
    marker: u32,
    proven: bool,
    sha: &str,
) -> String {
    let wl = writes
        .iter()
        .map(|(a, v)| format!("{a:#x}={v:#x}"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut m = String::new();
    m.push_str("payload manifest (offline artifact; hardware execution is a separately gated decision)\n");
    m.push_str(&format!("  family:  {family}\n"));
    m.push_str(&format!("  gate:    {gate_desc}\n"));
    m.push_str(&format!("  writes:  {wl}\n"));
    if family == "ad102" {
        m.push_str(&format!("  marker:  {marker:#x}\n"));
    }
    m.push_str(&format!("  sha256:  {sha}\n"));
    if family == "tu102" && writes.len() > 10 {
        let level = if writes.len() <= 328 {
            "FIELD-PROVEN (attempt10: depth-328 completed, CANARY-PRE a=0xc0de101d = the last cycle value - silicon has no write-count wall; 328 is the geometric bound, the pitch grid must end below the primary window at 0xF910; the INTERP still stalls past ~pitch 30, a known model gap documented in tests/chain_replay.rs)"
        } else {
            "UNPROVEN: past the 328-pitch geometric bound - exceeding it needs the secondary-base re-pivot, a separate design step (docs/pivot-research.md)"
        };
        m.push_str(&format!("  extension: {} writes on the pitch grid - {level}\n", writes.len().saturating_sub(10)));
    }
    m.push_str("  preconditions:\n");
    m.push_str("    - cold FEAT PLM write-enable nibble [7:4] must read 8 (0 = professional template: the payload write cannot latch, issue #237)\n");
    match (family, gate_desc.starts_with("bar1")) {
        ("tu102", _) | ("tu11x", _) => {
            m.push_str("    - Turing handoff: GSP-RM rejects the unlock state on TU11x in BOTH shapes (open #246; relocked 0xffffffef #280) - the relock tail is proven on TU102 only (#103/#240); note the relock already writes factory 0xffffff8f (the 0xffffffef readback is silicon stickiness, board-variable), so the TU11x legacy-driver lane is the open discriminator\n");
        }
        ("ga102", _) => {
            m.push_str("    - GA10x verdict is the wait-PLM flip; SS0=0x88888888 / SS1 low nibble 8 are HOST-side writes after the flip\n");
        }
        ("ad102", true) => {
            m.push_str("    - AD102 BAR1: host CYA/CFG writes are dropped even with the PLMs open; the SEC2 payload writes are the only proven path (eight-card evidence)\n");
            m.push_str("    - verify post-FLR: the four target readbacks plus ReBAR-capability consistency\n");
        }
        ("ad102", false) => {
            m.push_str("    - Ada verdict is the marker/HALT/readback triad; FBPA reading 0xffffff0f is non-fatal\n");
        }
        _ => {}
    }
    if !proven {
        m.push_str("    - UNPROVEN: simulation-validated only; no hardware evidence exists for this construction\n");
    }
    m
}

fn variant(fuc4: bool, crypt: bool) -> isa::Variant {
    if fuc4 {
        // crypt is meaningless on fuc4 (no CRYPT feature before v5)
        isa::FUC4
    } else if crypt {
        isa::FUC5_CRYPT
    } else {
        isa::FUC5
    }
}

fn cmd_dis(args: &[String]) {
    let mut file = None;
    let mut base = 0u64;
    let mut crypt = false;
    let mut fuc4 = false;
    let mut all = false;
    // --from <va> [--count N]: decode sequentially from an exact VA (the
    // linear sweep from 0 desyncs in regions with embedded data; trace pcs
    // are the authoritative anchors)
    let mut from: Option<u64> = None;
    let mut count = 64usize;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--base" => base = parse_num(it.next().expect("--base value")),
            "--crypt" => crypt = true,
            "--fuc4" => fuc4 = true,
            "--all-offsets" => all = true,
            "--from" => from = Some(parse_num(it.next().expect("--from value"))),
            "--count" => count = parse_num(it.next().expect("--count value")) as usize,
            _ => file = Some(a.clone()),
        }
    }
    let buf = read_file(file.expect("input file"));
    let var = variant(fuc4, crypt);
    if let Some(va) = from {
        let mut pos = va;
        for _ in 0..count {
            let Some(off) = pos.checked_sub(base) else { break };
            let off = off as usize;
            if off >= buf.len() {
                break;
            }
            let insn = decode::decode_one(&buf, off, base, var);
            if insn.is_unknown() {
                println!("{:06x} n={} {} [unknown: {}]", insn.pos, insn.oplen, insn.render(),
                    insn.unknown.iter().map(|b| format!("{b:02x}")).collect::<String>());
            } else {
                println!("{:06x} n={} {}", insn.pos, insn.oplen, insn.render());
            }
            pos += insn.oplen.max(1) as u64;
        }
    } else if all {
        for off in 0..buf.len() {
            let insn = decode::decode_one(&buf, off, base, var);
            println!("{off:06x} {}: {}", insn.oplen, insn.render());
        }
    } else {
        for insn in decode::decode_linear(&buf, base, var) {
            if insn.is_unknown() {
                println!("{:06x} n={} {} [unknown: {}]", insn.pos, insn.oplen, insn.render(),
                    insn.unknown.iter().map(|b| format!("{b:02x}")).collect::<String>());
            } else {
                println!("{:06x} n={} {}", insn.pos, insn.oplen, insn.render());
            }
        }
    }
}

fn cmd_scan(args: &[String]) {
    let mut file = None;
    let mut base = None;
    let mut crypt = false;
    let mut fuc4 = false;
    let mut check: Vec<u64> = Vec::new();
    let mut dump: Option<String> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--base" => base = Some(parse_num(it.next().expect("--base value"))),
            "--crypt" => crypt = true,
            "--fuc4" => fuc4 = true,
            "--dump" => dump = Some(it.next().expect("--dump path").to_string()),
            "--check" => {
                for s in it.next().expect("--check list").split(',') {
                    check.push(parse_num(s));
                }
            }
            _ => file = Some(a.clone()),
        }
    }
    let buf = read_file(file.expect("input file"));
    let base = base.expect("--base required");
    let map: BTreeMap<u64, scan::Candidate> = scan::scan(&buf, base, variant(fuc4, crypt));
    println!("candidates: {}", map.len());
    if let Some(path) = dump {
        // Exhaustive census dump (one line per candidate; the mid-entry scan
        // is by construction every byte offset): va, len, tags, text.
        use std::io::Write as _;
        let mut f = std::io::BufWriter::new(std::fs::File::create(&path).expect("create dump"));
        for (va, c) in map.iter() {
            let tags: Vec<String> = c.tags.iter().map(|t| format!("{t:?}")).collect();
            let text = c.path.replace(['\n', '\r'], " | ");
            writeln!(f, "{va:#07x} {} [{}] {}", c.len, tags.join(","), text).expect("write dump");
        }
        println!("dumped to {path}");
    }
    if !check.is_empty() {
        for (va, found) in scan::check_sites(&map, &check) {
            match found {
                Some(tags) => println!("  {va:#07x}: HIT {tags:?}"),
                None => println!("  {va:#07x}: miss"),
            }
        }
    }
    for (va, c) in map.iter().take(40) {
        println!("  {va:#07x} n={} {:?} {}", c.len, c.tags, c.text);
    }
}

/// Composite gadget walk (census lcall-truncation closure): re-walk every
/// byte offset following calls with the interpreter's exact ABI, reporting
/// the composites that perform a register-indirect I/O write and end in a
/// frame-slot return, with their net frame cost.
fn cmd_composite(args: &[String]) {
    let mut file = None;
    let mut base = None;
    let mut crypt = false;
    let mut fuc4 = false;
    let mut max_depth = 4usize;
    let mut dump: Option<String> = None;
    let mut check: Vec<u64> = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--base" => base = Some(parse_num(it.next().expect("--base value"))),
            "--crypt" => crypt = true,
            "--fuc4" => fuc4 = true,
            "--max-depth" => max_depth = parse_num(it.next().expect("--max-depth value")) as usize,
            "--dump" => dump = Some(it.next().expect("--dump path").to_string()),
            "--check" => {
                for s in it.next().expect("--check list").split(',') {
                    check.push(parse_num(s));
                }
            }
            _ => file = Some(a.clone()),
        }
    }
    let buf = read_file(file.expect("input file"));
    let base = base.expect("--base required");
    let var = variant(fuc4, crypt);
    println!("composite walk: max-depth {max_depth}");
    for va in &check {
        match compo::walk_composite(&buf, base, var, *va, max_depth, 500) {
            Some(c) => println!(
                "  check {va:#07x}: end={} cost={} steps={} sp_ops={:?} io={:?}\n    path: {}",
                c.end, c.cost, c.steps, c.sp_ops, c.io_forms, c.path
            ),
            None => println!("  check {va:#07x}: no walk"),
        }
    }
    let mut results: Vec<compo::Composite> = Vec::new();
    for off in 0..buf.len() {
        let entry = base + off as u64;
        if let Some(c) = compo::walk_composite(&buf, base, var, entry, max_depth, 500) {
            if !c.io_forms.is_empty() && c.end == "ret-frame" {
                results.push(c);
            }
        }
    }
    results.sort_by_key(|c| (c.cost, c.entry_va));
    println!(
        "io-write ret-frame composites: {} (of {} offsets)",
        results.len(),
        buf.len()
    );
    let mut buckets: BTreeMap<i64, usize> = BTreeMap::new();
    for c in &results {
        *buckets.entry(c.cost).or_default() += 1;
    }
    for (cost, n) in &buckets {
        println!("  cost {cost:>5}: {n} composites");
    }
    if let Some(path) = dump {
        use std::io::Write as _;
        let mut f = std::io::BufWriter::new(std::fs::File::create(&path).expect("create dump"));
        for c in &results {
            let io = c.io_forms.join(" ; ");
            let ops: Vec<String> = c.sp_ops.iter().map(|k| format!("{k:#x}")).collect();
            writeln!(
                f,
                "{:#07x} cost={} steps={} sp_ops=[{}] io=[{}] {} | {}",
                c.entry_va, c.cost, c.steps, ops.join(","), io, c.path, c.end
            )
            .expect("write dump");
        }
        println!("dumped to {path}");
    }
}

/// Compare our linear decode against an envydis lst (offset, length,
/// mnemonic only). The reference lst addresses file offsets directly; our
/// base is added to positions, so pass --base 0 for lst comparison.
fn cmd_lst_compare(args: &[String]) {
    let mut file = None;
    let mut lst = None;
    let mut base = 0u64;
    let mut crypt = false;
    let mut fuc4 = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--base" => base = parse_num(it.next().expect("--base value")),
            "--crypt" => crypt = true,
            "--fuc4" => fuc4 = true,
            _ => {
                if file.is_none() {
                    file = Some(a.clone());
                } else if lst.is_none() {
                    lst = Some(a.clone());
                }
            }
        }
    }
    let buf = read_file(file.expect("input file"));
    let lst_text = std::fs::read_to_string(lst.expect("reference lst")).expect("lst");
    // reference: (offset, mnemonic) pairs from the lst's canonical stream
    let want = decode::parse_lst(&lst_text);
    let var = variant(fuc4, crypt);
    let got = decode::decode_linear(&buf, base, var);
    let mut mismatches = 0usize;
    for (i, (off, mn)) in want.iter().enumerate() {
        match got.get(i) {
            // lst addresses are file offsets of the plaintext; our pos is
            // base + file offset, so compare modulo the base.
            Some(insn) if insn.pos - base == *off && insn.name == *mn => {}
            Some(insn) => {
                mismatches += 1;
                if mismatches <= 10 {
                    println!("MISMATCH #{i}: lst {off:06x} {mn} vs got {:06x} {} ({})", insn.pos - base, insn.name, insn.render());
                }
            }
            None => {
                mismatches += 1;
                if mismatches <= 10 {
                    println!("MISMATCH #{i}: lst {off:06x} {mn} vs got <end>");
                }
            }
        }
    }
    println!("reference {} instructions, ours {}, mismatches {}", want.len(), got.len(), mismatches);
    if mismatches > 0 || want.len() != got.len() {
        std::process::exit(1);
    }
}

fn cmd_run(args: &[String]) {
    let mut file = None;
    let mut base = 0u64;
    let mut trace = false;
    let mut steps = 20_000_000u64;
    let mut sig_len = 0x10u32;
    let mut sig_hex = String::new();
    let mut sig_file: Option<String> = None;
    let mut brk: Option<u32> = None;
    let mut no_stop_after_dma = false;
    // chain-replay overrides: start mid-flow with a preloaded DMEM (the
    // CMP50-grammar derivation drives these - run the payload's walk
    // directly instead of the booter's own flow)
    let mut dmem_file: Option<String> = None;
    let mut dmem_at = 0x600u32;
    let mut start_pc: Option<u32> = None;
    let mut start_sp: Option<u32> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--base" => base = parse_num(it.next().expect("--base value")),
            "--trace" => trace = true,
            "--steps" => steps = parse_num(it.next().expect("--steps value")),
            "--sig-len" => sig_len = parse_num(it.next().expect("--sig-len value")) as u32,
            "--sig-hex" => sig_hex = it.next().expect("--sig-hex value").to_string(),
            "--sig-file" => sig_file = Some(it.next().expect("--sig-file value").to_string()),
            "--break" => brk = Some(parse_num(it.next().expect("--break value")) as u32),
            "--no-stop-after-dma" => no_stop_after_dma = true,
            "--dmem-file" => dmem_file = Some(it.next().expect("--dmem-file value").to_string()),
            "--dmem-at" => dmem_at = parse_num(it.next().expect("--dmem-at value")) as u32,
            "--start-pc" => start_pc = Some(parse_num(it.next().expect("--start-pc value")) as u32),
            "--start-sp" => start_sp = Some(parse_num(it.next().expect("--start-sp value")) as u32),
            _ => file = Some(a.clone()),
        }
    }
    let buf = read_file(file.expect("input file"));
    let mut ip = falcgen::interp::Interp::new();
    ip.max_steps = steps;
    ip.trace = trace;
    ip.break_pc = brk;
    ip.stop_after_dma = !no_stop_after_dma;
    if let Some(path) = &dmem_file {
        let bytes = read_file(path.clone());
        let at = dmem_at as usize;
        assert!(at + bytes.len() <= ip.dmem.len(), "dmem-file overruns DMEM");
        ip.dmem[at..at + bytes.len()].copy_from_slice(&bytes);
        if let Some(pc) = start_pc {
            ip.pc = pc;
        }
        if let Some(sp) = start_sp {
            ip.sp = sp;
        }
        // the seed/meta flow did not run - no host_buffers, no meta
        ip.run(&buf, base);
        let writes = ip.io_writes.len();
        println!(
            "chain replay: halted={} reason={} steps={} io_writes={} xdma_dropped={:#x}",
            ip.halted, ip.exit_reason, ip.steps, writes, ip.xdma_dropped
        );
        for (a, v) in &ip.io_writes {
            println!("  io[{a:#010x}] = {v:#010x}");
        }
        return;
    }
    ip.max_steps = steps;
    ip.trace = trace;
    ip.break_pc = brk;
    ip.stop_after_dma = !no_stop_after_dma;
    ip.seed_meta_sig_len(sig_len);
    if let Some(path) = sig_file {
        // payload from file (64000-byte payloads exceed the command-line
        // limit; the file is a synth --out product or hand-crafted probe)
        ip.host_buffers.push(read_file(path));
    } else if !sig_hex.is_empty() {
        let bytes: Vec<u8> = (0..sig_hex.len() / 2)
            .map(|i| u8::from_str_radix(&sig_hex[i * 2..i * 2 + 2], 16).unwrap())
            .collect();
        ip.host_buffers.push(bytes);
    } else {
        ip.host_buffers.push(vec![0xaau8; 0x1000]);
    }
    ip.run(&buf, base);
    println!(
        "halted={} reason={} steps={} last_dma_sp={:?} xdma_dropped={:#x}",
        ip.halted, ip.exit_reason, ip.steps, ip.last_dma_sp, ip.xdma_dropped
    );
    println!("dma copies: {:?}", ip.dma_copies.iter().map(|d| (d.dst, d.len)).collect::<Vec<_>>());
    if let Some(sp) = ip.last_dma_sp {
        println!("stack dump (sp={sp:#x}):");
        let top = (sp as usize).min(0x10000);
        let lo = top.saturating_sub(0x100);
        let mut a = lo;
        while a + 4 <= 0x10000 {
            let v = u32::from_le_bytes(ip.dmem[a..a + 4].try_into().unwrap());
            let tag = if v == 0xd2408 { " <== canary" } else if (0x100..0x8500).contains(&v) { " <== imem-range (ret?)" } else { "" };
            println!("  {a:#06x}: {v:#010x}{tag}");
            a += 4;
        }
    } else {
        let n = ip.io_writes.len();
        println!("io writes: {} total; last 40: {:?}", n,
            ip.io_writes.iter().rev().take(40).rev().map(|(a, v)| (format!("{a:#x}"), format!("{v:#x}"))).collect::<Vec<_>>());
        // stack-tail dump (the validator frames live at 0xff00+)
        let mut a = 0xff00usize;
        while a + 4 <= 0x10000 {
            let v = u32::from_le_bytes(ip.dmem[a..a + 4].try_into().unwrap());
            if v != 0 {
                println!("  {a:#06x}: {v:#010x}");
            }
            a += 4;
        }
    }
}
