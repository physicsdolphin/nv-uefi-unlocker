use falcgen::{compo, decode, isa, scan};
use falcgen::sim::{detect_lane, family_of, SimLane};
mod nvapi_rom;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{BufWriter, IsTerminal, Write};
use std::process::ExitCode;
use std::rc::Rc;

/// Minimal ANSI styling for the help screen. No dependencies: the codes
/// are emitted only when stdout is a terminal and NO_COLOR / TERM=dumb are
/// absent (`--no-color` forces them off).
struct Paint {
    on: bool,
}

/// Enable VT sequence processing on the Windows console so raw ANSI
/// colors render in classic conhost / PowerShell 5.1 too (PowerShell 7
/// and Windows Terminal already have it on; a redirected stdout simply
/// fails the console-mode query and is left alone).
#[cfg(windows)]
fn enable_vt() {
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const ENABLE_VIRTUAL_TERMINAL_PROCESSING: u32 = 0x0004;
    extern "system" {
        fn GetStdHandle(n: u32) -> *mut core::ffi::c_void;
        fn GetConsoleMode(h: *mut core::ffi::c_void, mode: *mut u32) -> i32;
        fn SetConsoleMode(h: *mut core::ffi::c_void, mode: u32) -> i32;
    }
    unsafe {
        let h = GetStdHandle(STD_OUTPUT_HANDLE);
        let mut mode = 0u32;
        if GetConsoleMode(h, &mut mode) != 0 {
            let _ = SetConsoleMode(h, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
        }
    }
}

#[cfg(not(windows))]
fn enable_vt() {}

impl Paint {
    fn auto() -> Self {
        let off = std::env::var_os("NO_COLOR").is_some()
            || std::env::var("TERM").map_or(false, |t| t == "dumb")
            || !std::io::stdout().is_terminal();
        Self { on: !off }
    }

    fn paint(&self, spec: &str, text: &str) -> String {
        if self.on {
            format!("\x1b[{spec}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }

    fn section(&self, text: &str) -> String {
        self.paint("1;36", text) // bold cyan
    }
    fn command(&self, text: &str) -> String {
        self.paint("1;32", text) // bold green
    }
    fn option(&self, text: &str) -> String {
        self.paint("33", text) // yellow
    }
    fn value(&self, text: &str) -> String {
        text.to_string() // default foreground (dim was unreadable)
    }
    fn example(&self, text: &str) -> String {
        self.paint("32", text) // green
    }
}

fn help_text(p: &Paint) -> String {
    let mut h = String::new();
    let mut l = |s: &str| {
        h.push_str(s);
        h.push('\n');
    };
    // Option rows: the label is padded while plain, then colored, so the
    // description column is stable (22) regardless of ANSI escapes.
    let opt = |label: &str, desc: &str| -> String {
        let pad = " ".repeat(19usize.saturating_sub(label.len()));
        format!("  {}{} {}", p.option(label), pad, desc)
    };

    l(&format!(
        "{} {} - NVIDIA V67 payload generator and falcon booter tools",
        p.paint("1", "falcgen"),
        p.paint("1", env!("CARGO_PKG_VERSION"))
    ));
    l("");
    l("A payload is a 64,000-byte V67 image: the target generation's hijack entry,");
    l("a chain of write ADDRESS=VALUE units, and a terminal. Pick the generation");
    l("(--family) and the writes (--writes, or a --gate preset); synth builds the");
    l("image, and sim replays that generation's decrypted booter against it.");
    l("");
    l(&p.section("QUICK START"));
    l("  # Generate for ONE generation with a specific A=V write combination:");
    l(&format!(
        "  {}",
        p.example("falcgen synth --family tu102 --writes 0x409650=0xffffffff,0x1fa828=0x0 --out unlock.bin")
    ));
    l("  #   --family = target generation; each comma-separated ADDRESS=VALUE");
    l("  #   pair is one register write, executed in order.");
    l("");
    l("  # Use pinned preset chains instead of hand-written writes:");
    l(&format!(
        "  {}",
        p.example("falcgen synth --family ga102 --gate ss --out unlock.bin")
    ));
    l(&format!(
        "  {}",
        p.example("falcgen synth --family ga102 --gate aon-all --out v67-ga102-aon.bin")
    ));
    l("  #   GA102 default 44-write PLM-only all-AON golden (#686 fix).");
    l(&format!(
        "  {}",
        p.example("falcgen synth --family tu102 --gate six --writes 0x409650=0xffffffff,0x1fa828=0x0 --out six.bin")
    ));
    l(&format!(
        "  {}",
        p.example("falcgen synth --family tu102 --gate pivot --writes 0x409650=0xffffffff,0x1fa828=0x0 --out pivot.bin")
    ));
    l(&format!(
        "  {}",
        p.example("falcgen synth --gate cmp40hx --out v67-cmp40hx-gen3.bin")
    ));
    l("  #   CMP 40HX (10de:1f0b) full unlock (SS host-side + Gen3) six-write preset.");
    l("");
    l("  # Replay that family's booter against the generated payload:");
    l(&format!(
        "  {}",
        p.example("falcgen sim --family 20 --payload unlock.bin --sec-dir <assets>")
    ));
    l("");
    l(&p.section("CORE CONCEPTS"));
    l(&opt("--family <gen>", "Target GPU generation:"));
    l("                      16 = tu11x (TU116/TU117)   20 = tu102 (TU10x)");
    l("                      30 = ga102 (GA10x)          40 = ad102 (AD10x)");
    l("                      aliases: tu116 tu106 ga106 ad107 ...");
    l(&opt(
        "--writes <list>",
        "Write chain: comma-separated ADDRESS=VALUE pairs run",
    ));
    l("                      in order. 0x409650=0xffffffff,0x1fa828=0x0");
    l("                      writes 0xffffffff to 0x409650, then 0 to 0x1fa828.");
    l("                      This list is the payload's ONLY policy input.");
    l(&opt(
        "--gate <name>",
        "A pinned write set instead of --writes (see GATES).",
    ));
    l("  payload             synth's --out product (64000 B, V67 image).");
    l("                      Never commit generated payloads to git.");
    l("");
    l(&p.section("COMMANDS"));
    l(&format!(
        "  {}         Generate a V67 payload from a write chain or gate preset.",
        p.command("synth")
    ));
    l(&format!(
        "  {}           Replay a family's decrypted booter against a payload.",
        p.command("sim")
    ));
    l(&format!(
        "  {}",
        p.command("dis, scan, composite, lst-compare, run")
    ));
    l("                Static analysis of decrypted booter images (see ANALYSIS).");
    l(&format!(
        "  {}",
        p.command("bip3-dis, bip3-walk, bip3-gen")
    ));
    l("                Pascal/Maxwell VBIOS devinit (BIT 'I' BIP3) tools:");
    l("                disassemble / walk+fuse gate / arbitrary-write payload.");
    l("");
    l(&p.section("SYNTH - generate a payload"));
    l(&format!(
        "  {} {} {}",
        p.command("falcgen synth"),
        p.option("--family <gen>"),
        p.value("(--writes <a>=<v>,... | --gate <name>)")
    ));
    l(&format!(
        "                {} {}",
        p.option("[--marker <hex>]"),
        p.option("[--golden <file>] [--out <file>]")
    ));
    l("");
    l(&opt(
        "--family <gen>",
        "Target generation (default tu102). Numbers or family names.",
    ));
    l(&opt(
        "--writes <list>",
        "Comma-separated ADDRESS=VALUE chain, hex or decimal.",
    ));
    l(&opt(
        "--gate <name>",
        "Named chain preset: ss | pivot | pivot-cycle | six | cmp40hx | bar1 | aon-all",
    ));
    l("                      (see GATES).");
    l(&opt(
        "--bar1-size <GiB>",
        "BAR1 size for --gate bar1 (only 64 has field evidence).",
    ));
    l(&opt(
        "--cycle-count <N>",
        "Write count for --gate pivot-cycle.",
    ));
    l(&opt("--marker <hex>", "Mailbox marker (ad102 four/bar1 only)."));
    l(&opt(
        "--golden <file>",
        "Compare the result byte-for-byte with a reference image.",
    ));
    l(&opt(
        "--out <file>",
        "Write the payload and a <file>.manifest.txt sidecar",
    ));
    l("                      (write chain, expected readbacks, preconditions).");
    l("");
    l("  Plain --writes capacity is mechanical: tu102 = 2, tu11x = 4 (0xD27");
    l("  lane), ga102 = 1, ad102 = 4 writes. The six/pivot gates admit their own longer chains.");
    l("");
    l(&p.section("SIM - replay a booter against a payload"));
    l(&format!(
        "  {} {} {}",
        p.command("falcgen sim"),
        p.option("--family <16|20|30|40>"),
        p.option("--payload <file>")
    ));
    l(&format!(
        "              {} {} {}",
        p.option("[--sec-dir <dir>]"),
        p.option("[--full-flow]"),
        p.option("[--steps N] [--out <file>] [--break <pc>]")
    ));
    l(&format!(
        "              {}",
        p.option("[--start-pc|--start-sp|--r0|--r1|--r3|--r9 <hex>]")
    ));
    l(&format!(
        "              {} {}",
        p.option("[--param <id>=<value> ...]"),
        p.option("[--no-imem] [--no-dmem-dump]")
    ));
    l("");
    l(&opt(
        "--family <g>",
        "16/20/30/40 or a family/die name (tu11x, tu106, ...).",
    ));
    l(&opt(
        "--payload <file>",
        "synth output (64000 B); the grammar is auto-detected.",
    ));
    l(&opt(
        "--sec-dir <dir>",
        "Decrypted booter assets (or env FALCGEN_SEC_DIR).",
    ));
    l(&opt(
        "--full-flow",
        "Start at the SEC entry instead of the hijack entry.",
    ));
    l(&opt(
        "--param <id>=<v>",
        "Seed a secure-service response (repeatable). The default",
    ));
    l("                      chain-replay lane needs it when a terminal reads the");
    l("                      service table, e.g. TU11x six: --param 0x8e04=1.");
    l(&opt(
        "--stall <id>",
        "Make a read-type service query never post its doorbell",
    ));
    l("                      (repeatable): the booter's response poll spins forever,");
    l("                      PTIMER frozen so no timeout rescues it. Models the");
    l("                      'external ACK never arrives in BOOT_DIRECT' stall behind");
    l("                      issue #286 (TU11x 0x7e62 terminal never HALTs on silicon");
    l("                      yet replays green). NOTE: the D27 release ids");
    l("                      (0x8e04/0x8e14/0x8e18) are queried by BOTH the park and");
    l("                      the completion terminal, so one --stall reproduces the");
    l("                      spin shape but is not completion-specific (the completion");
    l("                      terminal's extra release pass + 0x8e18 write are).");
    l(&opt("--no-imem", "Skip the static IMEM listing."));
    l(&opt("--no-dmem-dump", "Skip the full DMEM dump."));
    l("");
    l(&p.section("BIP3 - Pascal/Maxwell devinit (BIT 'I') tools"));
    l("  falcgen bip3-dis <rom> [--entry 0xNN] [--ram-groups N] [--count N]");
    l("  falcgen bip3-walk <rom> [--entry 0xNN] [--ram-groups N]");
    l("  falcgen bip3-gen [--writes <a>=<v>,...] [--writes-file <file>]");
    l("        [--zero-sense] [--en-sw] [--shadows <8 hex values>]");
    l("        [--skip-shadow <addr>]... [--no-compact] [--seq-max N]");
    l("        [--max-bytes N]");
    l("        [--rom <vbios>|nvapi] [--gpu <index>|--gpu-bus <bus>]");
    l("        [--entry 0xNN] [--ram-groups N] [--inspect]");
    l("        [--out <file>] [--golden <file>]");
    l("  Arbitrary register offsets and arbitrary write counts are accepted (no");
    l("  fixed write-slot limit). Adjacent ascending addresses compact into 0x58");
    l("  sequences (up to 255 values each; --seq-max lowers the cap).");
    l("  --no-compact emits one 0x7A per write.");
    l("  FUSECTRL allows only 0x04000000/0x04000003/0; FUSEADDR/FUSEWDATA/");
    l("  FUSETIME_* are refused. --rom measures free 0x71 padding and checks fit.");
    l("  --rom nvapi (alias auto) reads the live VBIOS directly through the");
    l("  built-in NVAPI wrapper (nvapi64.dll -> NvAPI_GPU_GetVbiosImage,");
    l("  V2 16-byte request + capacity ladder; no external tool, no temp file);");
    l("  --gpu-bus <bus> selects the target GPU by PCI bus (preferred exact");
    l("  selector); --gpu <index> is the 0-based fallback. With >1 NVAPI GPU");
    l("  and no selector, --rom nvapi refuses and lists index/bus/PCI ID.");
    l("  --pascal-unlock-clear in ssdiag likewise needs exactly one card match.");
    l("");
    l(&p.section("ANALYSIS - inspect decrypted booter images"));
    l(&format!(
        "  {}",
        p.value("falcgen dis <file> [--base <va>] [--crypt] [--all-offsets]")
    ));
    l(&format!(
        "  {}",
        p.value("falcgen scan <file> --base <va> [--check <va>,<va>,...] [--crypt]")
    ));
    l(&format!(
        "  {}",
        p.value("falcgen composite <file> --base <va> [--max-depth N] [--dump <file>] [--crypt]")
    ));
    l(&format!(
        "  {}",
        p.value("falcgen lst-compare <file> <reference.lst> --base <va>")
    ));
    l(&format!(
        "  {}",
        p.value("falcgen run <file> --base <va> [--trace] [--steps N] [--sig-len N]")
    ));
    l(&format!(
        "              {}",
        p.value("[--sig-hex XX..] [--break <pc>] [--no-stop-after-dma]")
    ));
    l("");
    l(&p.section("GATES - --gate presets for synth"));
    l("  ss             Factory unlock chain (FEAT PLM + WPR2_HI); ad102 =");
    l("                 FEAT_PLM + XVE_PLM + RECONFIG_PLM + FEAT_PLM_0 + XVE_D4_PLM +");
    l("                 XVE_D0_PLM (six-write grammar).");
    l("                 Pinned goldens: tu102 b0ec9029, tu11x 56e5addb,");
    l("                 ga102 632b6828 (default aon-all), 2a0aa1f8 (legacy 1-write), ad102 703f922c.");
    l("                 tu11x = $r3 entry + write-only 0xD27 terminal (four");
    l("                 Gen3/fuse PLM gates; host fuse-shadow + clean FLR).");
    l("  pivot          CMP50 stack-pivot chain; tu102 2..=328, ga102 2..=59 writes.");
    l("  six            6-write recipes chain + the family's own terminal. ga102/");
    l("                 ad102 FIELD-PROVEN; tu102 FIELD-PROVEN with pivot-terminal");
    l("                 grafted; tu11x interp-green (FIELD-UNPROVEN).");
    l("  four           N-stop in-window writer, 1..=4 writes (requires --writes).");
    l("                 tu102 = stock tail, ad102 = marker tail, tu11x = the 0x7E9A");
    l("                 park exit. Replay-green, FIELD-UNPROVEN.");
    l("  four-d27       tu11x only: the four-write headroom on the field-proven");
    l("                 $r3 entry (r3@0xF938, V1@0xF940, A1@0xF944) with the");
    l("                 WRITE-ONLY 0xD27 release (0x8E18<-0, 0x8E08<-0xC2) ->");
    l("                 0xCBD -> 0x1CDD -> exit. No D66 header read / CCB ack");
    l("                 wait, so it halts under total read starvation (#286).");
    l("                 Standard golden opens DEBUGCTRL/FLOORSWEEP/XVE_B/XP3G.");
    l("  pivot-cycle    Cycle-valued pivot chain (--cycle-count N).");
    l("  cmp40hx        tu102 only: CMP 40HX (10de:1f0b) full unlock (SS + Gen3)");
    l("                 payload on the six-write stackpivot grammar: FEAT_PLM open");
    l("                 (host writes SS0/SS1 selector phase), DEBUGCTRL_PLM/");
    l("                 XVE_B_PLM/XP3G_PLM0 open, WPR2_HI=0, WPR2_LO=0x1ffffe00.");
    l("                 The terminal (D27/1CDD/7C43) leaves FEAT + the three gates");
    l("                 open for the loader host phase; loader closes FEAT_PLM after");
    l("                 the selector phase and runs the fuse-shadow stage. Aliases:");
    l("                 `cmp-gen3` (original name) and `40hx`. Interp-replay green;");
    l("                 FIELD-UNPROVEN pending 10de:1f0b silicon.");
    l("  aon-all        ga102 only: DEFAULT 44-write PLM-only all-AON golden");
    l("                 (FEAT_PLM/FEAT_PLM_0 + XVE C/D4/ED0/D0/B/fe4/D8/ff4 +");
    l("                 FEAT tail 0x823b00..1c (b04 GFX_SPEED_SELECT, b08 KFUSE,");
    l("                 b0c/b10 GPC reshift, b18 MEMQUAL, b1c SECURITY_MONITOR;");
    l("                 b14 stock-open omitted) + XP3G_PHY 0x8e1b0..ec +");
    l("                 PTRIM_SYS 8 + NV_P2P + PTRIM_GPC + PMGR). Opens PLM gates only; SS/Quadro and");
    l("                 SRIOV/ReBAR/ECC value writes stay host-side (loader writes");
    l("                 SS0/SS1/Quadro behind the opened FEAT gate, so");
    l("                 quadro=false is authoritative). #686 fix: dropped the");
    l("                 former payload's Quadro/SS0/SS1/witness writes.");
    l("  bar1           ad102 BAR1 construction (--bar1-size <GiB>).");
    l("");
    l(&p.section("NOTES"));
    l("  --no-color / NO_COLOR=1 disable ANSI styling. Exit codes: 0 ok,");
    l("  1 runtime error, 2 usage error. Generated payloads and decrypted");
    l("  assets never enter git; pin and regenerate them locally instead.");

    h
}

fn usage() -> ! {
    eprint!("{}", help_text(&Paint::auto()));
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
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    // --help/-h/help prints the styled help on any command line and exits 0.
    if raw_args
        .iter()
        .any(|a| a == "--help" || a == "-h" || a == "help")
    {
        let on = !raw_args.iter().any(|a| a == "--no-color") && Paint::auto().on;
        if on {
            enable_vt();
        }
        print!("{}", help_text(&Paint { on }));
        return ExitCode::SUCCESS;
    }
    // --no-color is accepted globally and only affects the help screen.
    let args: Vec<String> = raw_args
        .into_iter()
        .filter(|a| a != "--no-color")
        .collect();
    const CMDS: [&str; 10] = ["synth", "dis", "scan", "composite", "lst-compare", "run", "sim", "bip3-dis", "bip3-walk", "bip3-gen"];
    // The subcommand is normally the first arg; tolerate leading flags
    // (e.g. `falcgen --sec-dir <dir> sim ...`) by locating the command
    // token and passing every other arg through in order.
    let idx = if args.first().is_some_and(|s| CMDS.contains(&s.as_str())) {
        0
    } else {
        match args.iter().position(|a| CMDS.contains(&a.as_str())) {
            Some(i) => i,
            None => usage(),
        }
    };
    let cmd = args[idx].as_str();
    let rest: Vec<String> = args.iter().enumerate().filter(|(j, _)| *j != idx).map(|(_, a)| a.clone()).collect();
    match cmd {
        "synth" => cmd_synth(&rest),
        "dis" => cmd_dis(&rest),
        "scan" => cmd_scan(&rest),
        "composite" => cmd_composite(&rest),
        "lst-compare" => cmd_lst_compare(&rest),
        "run" => cmd_run(&rest),
        "sim" => cmd_sim(&rest),
        "bip3-dis" => cmd_bip3_dis(&rest),
        "bip3-walk" => cmd_bip3_walk(&rest),
        "bip3-gen" => cmd_bip3_gen(&rest),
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
    let mut cycle_period = 32u32;
    let mut cycle_phase = 0u32;
    let mut cycle_base = 0xC0DE_1000u32;
    let mut cycle_target = 0x1480u32;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--writes" => {
                writes_s = Some(
                    it.next()
                        .unwrap_or_else(|| {
                            eprintln!("falcgen synth: --writes requires a value");
                            std::process::exit(2);
                        })
                        .to_string(),
                )
            }
            "--gate" => {
                gate = Some(
                    it.next()
                        .unwrap_or_else(|| {
                            eprintln!("falcgen synth: --gate requires a value");
                            std::process::exit(2);
                        })
                        .to_string(),
                )
            }
            "--bar1-size" => {
                bar1_size = Some(parse_gib(it.next().expect("--bar1-size value")))
            }
            "--cycle-count" => {
                cycle_count = Some(parse_num(it.next().expect("--cycle-count value")) as usize)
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
    // Canonical full-unlock preset name is `cmp40hx`; keep the earlier
    // `cmp-gen3` name and the short `40hx` alias for compatibility.
    if let Some(g) = gate.as_deref() {
        if matches!(g, "cmp-gen3" | "40hx") {
            gate = Some("cmp40hx".to_string());
        }
    }
    if !falcgen::synth::FAMILIES.contains(&family.as_str()) {
        eprintln!(
            "falcgen synth: unknown family '{family}' ({})",
            falcgen::synth::FAMILIES.join("|")
        );
        std::process::exit(2);
    }
    if gate.is_some()
        && writes_s.is_some()
        && !matches!(gate.as_deref(), Some("pivot") | Some("six") | Some("four") | Some("four-d27"))
    {
            eprintln!("falcgen synth: --gate and --writes are mutually exclusive (except --gate pivot, whose secondary pitches the writes parameterize, --gate six, whose frame slots the writes fill, and --gate four/four-d27, whose in-window slots the writes fill)");
        std::process::exit(2);
    }

    // Resolve the write chain: a named gate preset or the raw --writes list.
    // `proven` tracks the evidence level reported in the manifest: presets
    // reproduce pinned tables; a raw chain or custom operands supplied to a
    // gate lane are novel until hardware-proven for that exact chain.
    let mut custom_gate_writes = false;
    let mut proven = gate.is_some();
    let gate_desc: String;
    let writes: Vec<(u32, u32)> = match gate.as_deref() {
        Some("ss") => {
            gate_desc = if family == "tu11x" {
                "ss tu11x (56e5addb… standard golden: field-proven $r3 entry + WRITE-ONLY 0xD27 terminal - DEBUGCTRL_PLM/FLOORSWEEP_PLM/XVE_B_PLM/XP3G_PLM0 <- 0xffffffff + 0x8E18<-0/0x8E08<-0xC2 -> 0xCBD -> 0x1CDD -> exit; no read-type service query; downstream cmp30hx-unlocker standard 4-gate flow: host volatile fuse-shadow + clean post-Gen3 FLR before Windows handoff)".to_string()
            } else if family == "ad102" {
                "ss ad102 (703f922c… default golden: FEAT_PLM 0x823804 + XVE_PLM 0x88ff4 + RECONFIG_PLM 0x8200d8 + FEAT_PLM_0 0x823800 + XVE_D4_PLM 0x88fec + XVE_D0_PLM 0x88fe8 <- 0xffffffff on the six-write AD10x grammar; six unique writes + marker 0x67b00001; replaces the legacy four-write 44c36b2d chain and retires the \\tx-ada-feat-only.txt marker; WPRCFG/FBPA/WPR stay stock; six-write grammar field-proven on AD107 and each gate individually field-evidenced; FEAT_PLM_0 opens the host-side AD10x ECC override window, XVE_D4/D0 the opt-in SRIOV arm; MSI-X unhide needs no payload gate)".to_string()
            } else {
                "ss (stock per-family unlock chain)".to_string()
            };
            falcgen::synth::preset_ss(&family).expect("ss preset exists for every family")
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
        Some("aon-all") => {
            if family != "ga102" {
                eprintln!("falcgen synth: --gate aon-all is ga102-only (the default 44-write PLM-only all-AON golden is defined for the GA10x payload family)");
                std::process::exit(2);
            }
            proven = true;
            gate_desc = "aon-all ga102 (default 44-write PLM-only AON golden, 2026-12-31; #686 fix: drops the former non-PLM Quadro/SS0/SS1/witness writes: 10 core PLM gates - FEAT_PLM 0x823804, FEAT_PLM_0 0x823800, XVE C/D4/ED0/D0 PLMs, XVE_B/fe4/D8/ff4 - plus 34 AON completeness/research PLM gates: FEAT tail 0x823b00..1c (0x823b04 GFX_SPEED_SELECT, 0x823b08 KFUSE, 0x823b0c/10 GPC reshift, 0x823b18 MEMQUAL, 0x823b1c SECURITY_MONITOR; 0x823b14 stock-open omitted; no value writes), XP3G_PHY 0x8e1b0..ec (16), PTRIM_SYS 8, NV_P2P 0x13affc, PTRIM_GPC 0x136ff0, PMGR 0x00e5c4; every write is a PLM gate <- 0xffffffff; SS0/SS1/Quadro are host-written behind FEAT_PLM so quadro=false stays authoritative; fits the GA102 base-pivot lane (59 capacity) and leaves SRIOV/ReBAR/ECC value writes to the opt-in host arms; readback remains the per-boot verdict)".to_string();
            falcgen::synth::preset_ga102_aon()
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
                Some(s) => {
                    custom_gate_writes = true;
                    proven = false;
                    parse_writes_or_exit(&s)
                }
                None => Vec::new(),
            }
        }
        Some("six") => {
            if !matches!(family.as_str(), "tu102" | "tu11x" | "ga102" | "ad102") {
                eprintln!("falcgen synth: --gate six is tu102|tu11x|ga102|ad102-only (the recipes.c direct-entry grammar)");
                std::process::exit(2);
            }
            let six_writes = match writes_s {
                Some(s) => {
                    custom_gate_writes = true;
                    parse_writes_or_exit(&s)
                }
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
                "tu102" => "six tu102 (the six-write + pivot-terminal graft, DEFAULT since 2026-12-03, no extra flags: the FF38 six-write dispatch delivers writes 1..5, write 5's tail links pc [0xFFC4]=0x5FF at sp=0xFFC8, the 0x5FF pop7 frame carries r6=0xC100 and pc=0x64EC (`mov $sp $r6`), the CMP50 secondary stack delivers write 6 via the stock slot grammar, and the end block then runs the pivot terminal verbatim - 0xD27 PRI cleanup (D200=0/D100=0x8E18/D200=0xC2/D100=0x8E08) -> 0x1CDD publisher (mbox0=0) -> 0x7C43 ladder -> `exit` @0x7D34 = CPUCTL HALT; FIELD-GREEN on the TU106 bench 2026-12-03 - six writes read back exactly, mbox0=0, core halted, WPR2 canonical, Windows GSP ACCEPTED the unlock state (docs/evidence/tu106-six-stackpivot-1203/); the stocktail control is retired from the CLI (its real write sets were FIELD-RED; the library replay probe remains); the old 0x6521 SE/CSB cascade is retired (FIELD-FAILED))".to_string(),
                "tu11x" => "six tu11x (recipes.c direct-entry grammar on the TU102 v3 dispatch contract + the TU116 stock-completion terminal, 2026-12-03: body 0x10b9 / writer tail 0x10ff / slot math shape-verified on TU116_sec_plain; frame 6 pc -> the booter's own completion block at 0x7e62 (`r10=3; r11=sp+0xf; lcall 0xd66`), whose lcall lowers sp by 4 so D66's 0x24-byte frame fits under the DMEM top; the block then runs the native 0x8e04/0x8e14/0x8e18/0x8e08 PRI/service release, the 0xccb selector (success falls through into 0xd27), 0x1bdc (register restore) and 0x1cdd (mailbox publish) to `exit` @0x7ec6; capacity exactly 6, padded by repeating the last entry; FIELD-UNPROVEN - replay-green on TU116_image_dbg+sec_plain with the 0x8e04 service header seeded (`--param 0x8e04=1`), 7,337 steps; no TU11x silicon round yet. The previous Cascade tail 0x7e9a is retired: it skipped the whole PRI/service release (the TU116 analogue of the TU102 stocktail defect). Analysis: docs/research/six-terminal-inheritance-2026-12-03.md)".to_string(),
                "ga102" => "six ga102 (recipes.c direct-entry grammar: the stock $r3-form epilogue pop delivers write-1, the writer body re-entered at its canary-save prologue carries A/V in r0/r1, and the writer tail self-delivers the next frame at a 0x18 stride; capacity exactly 6, padded by repeating the last entry; FIELD-PROVEN on GA106 2026-11-30 - canary-pre a=0xc0de00a5 b=0xc0de00a4 = 6/6 delivered, attempt B5; the loader's canary registers are the witness registers 0x1480/0x1484)".to_string(),
                _ => "six ad102 (AD10x cycle grammar at pitch 0x24: token 0x33FC / V-popper 0x21B2 / form 0x7A02 / writer 0x256F tail 0x25C4, canary 0x5F50; capacity exactly 6; FIELD-PROVEN on AD107 10de:28e0 (G614JV 4060L) 2026-11-30 first shot - SEC2 mailbox0=0x67b00001 = full six-write walk + marker publish + clean exit, and pre-FLR WITNESS 0x1480/0x1484/0x1488 = 0xc0de0103/04/05 = the delivered chain tail; docs/evidence/ad107-28e0/; family-portable: the assets and grammar are the AD102 extraction, the die is AD107)".to_string(),
            };
            proven = if custom_gate_writes {
                false
            } else {
                !matches!(family.as_str(), "tu11x")
            };
            six_writes
        }
        Some("four") | Some("four-d27") => {
            let d27 = gate.as_deref() == Some("four-d27");
            if d27 && family != "tu11x" {
                eprintln!("falcgen synth: --gate four-d27 is tu11x-only (the write-only 0xD27 terminal runs on the TU116 booter's geometry)");
                std::process::exit(2);
            }
            if !matches!(family.as_str(), "tu102" | "tu11x" | "ad102") {
                eprintln!("falcgen synth: --gate four is tu102|tu11x|ad102-only (the N-stop in-window four-write paradigm; ga102 uses the pivot grid)");
                std::process::exit(2);
            }
            let four_writes = match writes_s {
                Some(s) => {
                    custom_gate_writes = true;
                    parse_writes_or_exit(&s)
                }
                None => {
                    eprintln!(
                        "falcgen synth: --gate {} requires --writes A=V,... (1..=4 in-window writes + the family's own terminal)",
                        if d27 { "four-d27" } else { "four" }
                    );
                    std::process::exit(2);
                }
            };
            if four_writes.is_empty() || four_writes.len() > falcgen::synth::FOUR_MAX_WRITES {
                eprintln!(
                    "falcgen synth: --gate four takes 1..={} writes (got {})",
                    falcgen::synth::FOUR_MAX_WRITES,
                    four_writes.len()
                );
                std::process::exit(2);
            }
            gate_desc = if d27 {
                format!(
                    "four-d27 tu11x (WRITE-ONLY terminal on the field-proven $r3 entry: {} writes + the 0xD27 0x8E18/0x8E08 service submits -> 0xCBD -> 0x1CDD -> exit; skips the D66 header read and the CCB ack wait, so it halts under total read starvation. 0.3.2's FF40-$r2 entry was falsified on TU117 (#286: r3=fill -> canary fail, mbox0=0x47, no write). Standard golden 56e5addb… opens the four fuse/PCIe PLM gates; downstream cmp30hx-unlocker standard flow applies the host volatile fuse-shadow overrides and clean post-Gen3 FLR before Windows handoff",
                    four_writes.len()
                )
            } else {
                format!(
                    "four {family} (N-stop in-window paradigm: {} writes + the family's stock park/handoff terminal; tu11x = the 0x7E9A park exit - clean halt, no service-release spin; replay-green, FIELD-UNPROVEN)",
                    four_writes.len()
                )
            };
            // The four-gate invocation (`--gate four-d27 --writes 0x210e0=0xffffffff,0x210dc=0xffffffff,0x88ab4=0xffffffff,0x8e1b0=0xffffffff`)
            // is the standard TU11x golden (56e5addb); any other custom chain stays UNPROVEN.
            let tu11x_d27_golden = d27
                && family == "tu11x"
                && falcgen::synth::preset_ss("tu11x").map(|p| p == four_writes).unwrap_or(false);
            if tu11x_d27_golden {
                custom_gate_writes = false;
                proven = true;
            } else {
                proven = false;
            }
            four_writes
        }
        Some("cmp40hx") => {
            if family != "tu102" {
                eprintln!("falcgen synth: --gate cmp40hx is tu102-only (the CMP 40HX full-unlock payload rides the TU102 six-write stackpivot grammar)");
                std::process::exit(2);
            }
            proven = false;
            gate_desc = "cmp40hx tu102 (CMP 40HX 10de:1f0b full unlock SS+Gen3 six-write payload on the proven six-stackpivot grammar: 0x409650 FEAT_PLM<-0xffffffff, 0x0210e0 DEBUGCTRL_PLM<-0xffffffff, 0x088ab4 XVE_B_PLM<-0xffffffff, 0x08e1b0 XP3G_PLM0<-0xffffffff, 0x1fa828 WPR2_HI<-0, 0x1fa824 WPR2_LO<-0x1ffffe00; aliases cmp-gen3/40hx; NO SS0/SS1 and NO FEAT close in the payload - loader writes SS0/SS1 under the open FEAT_PLM, closes FEAT_PLM to 0xffffff8f with readback, then runs the Gen3 fuse-shadow host phase; FLOORSWEEP_PLM is not opened; terminal D27/1CDD/7C43 leaves FEAT + the three gates open; interp-replay green, FIELD-UNPROVEN pending 10de:1f0b silicon)".to_string();
            falcgen::synth::preset_cmp40hx()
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
        Some(other) => {
            eprintln!("falcgen synth: unknown gate '{other}' (ss|pivot|pivot-cycle|six|four|cmp40hx|cmp-gen3|40hx|bar1|aon-all)");
            std::process::exit(2);
        }
        None => {
            gate_desc = "custom write chain (operands unproven on hardware)".to_string();
            proven = false;
            match writes_s.as_deref() {
                Some(s) => parse_writes_or_exit(s),
                None => Vec::new(),
            }
        }
    };
    let gate_desc = if custom_gate_writes {
        format!("{gate_desc} [custom --writes: operands UNPROVEN]")
    } else {
        gate_desc
    };

    // Marker: only the AD102 payload carries a mailbox marker; the other
    // families' verdicts are PLM-flip / readback-only. The bar1 gate
    // defaults to its own marker (0x67b00004, the eight-card artifact).
    let marker = match (marker_arg, family.as_str()) {
        (Some(m), "ad102") if gate.as_deref() != Some("six") => m,
        (Some(_), "ad102") => {
            eprintln!("falcgen synth: --marker does not apply to --gate six (its completion marker is structural: six publishes the stock 0x67b00001)");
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

    if writes.is_empty() && gate.as_deref() != Some("pivot") {
        eprintln!("falcgen synth: the write chain must not be empty");
        std::process::exit(2);
    }
    if gate.is_none() && family == "ad102" && writes.len() != 4 {
        eprintln!(
            "falcgen synth: ad102 plain --writes requires exactly 4 writes (got {}); use --gate four/bar1/six for other shapes",
            writes.len()
        );
        std::process::exit(2);
    }
    let budget = falcgen::synth::write_budget(&family);
    if !matches!(
        gate.as_deref(),
        Some("pivot") | Some("pivot-cycle") | Some("six") | Some("four") | Some("four-d27") | Some("cmp40hx") | Some("aon-all") | Some("ss")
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
        "tu102" if gate.as_deref() == Some("cmp40hx") => falcgen::synth::synth_cmp40hx(),
        "ga102" if gate.as_deref() == Some("aon-all") => {
            falcgen::synth::synth_ga102_aon()
        }
        "ga102" if gate.as_deref() == Some("pivot-cycle") => {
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
        "tu102" if gate.as_deref() == Some("four") => {
            falcgen::synth::synth_four_tu102_r3_golden(&writes)
        }
        "tu11x" if gate.as_deref() == Some("four-d27") => {
            falcgen::synth::synth_four_tu11x_d27(&writes)
        }
        "tu11x" if gate.as_deref() == Some("four") => {
            falcgen::synth::synth_four_tu11x(&writes)
        }
        "ad102" if gate.as_deref() == Some("four") => {
            falcgen::synth::synth_four_ad102(&writes)
        }
        "tu102" | "tu11x" | "ga102" | "ad102" if gate.as_deref() == Some("six") => {
            falcgen::synth::synth_six(family.as_str(), &writes)
        }
        "tu102" => falcgen::synth::synth(&writes, &geo),
        "tu11x" => {
            if writes.len() > falcgen::synth::FOUR_MAX_WRITES {
                eprintln!(
                    "falcgen synth: tu11x carries 1..={} writes on the $r3 write-only-D27 lane (got {})",
                    falcgen::synth::FOUR_MAX_WRITES,
                    writes.len()
                );
                std::process::exit(2);
            }
            falcgen::synth::synth_four_tu11x_d27(&writes)
        }
        "ga102" => falcgen::synth::synth_ga102(&writes),
        "ad102" if gate.as_deref() == Some("ss") => {
            falcgen::synth::synth_six_ad102(&writes)
        }
        "ad102" => falcgen::synth::synth_ad102(&writes, marker),
        _ => unreachable!("family validated above"),
    };
    let got = falcgen::synth::sha256_hex(&payload);
    println!("payload: {} bytes, sha256 {}", payload.len(), got);
    if let Some(path) = out {
        std::fs::write(&path, &payload).expect("write payload");
        let manifest = manifest_text(
            &family,
            &gate_desc,
            &writes,
            marker,
            proven,
            custom_gate_writes,
            &got,
        );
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

fn parse_hex_u32(raw: &str, what: &str, token: &str) -> Result<u32, String> {
    let t = raw.trim();
    if t.is_empty() {
        return Err(format!("empty {what} in write '{token}'"));
    }
    let digits = t
        .strip_prefix("0x")
        .or_else(|| t.strip_prefix("0X"))
        .unwrap_or(t);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!(
            "invalid hex {what} '{raw}' in write '{token}'"
        ));
    }
    u32::from_str_radix(digits, 16)
        .map_err(|_| format!("{what} out of 32-bit range in write '{token}'"))
}

/// Parse `--writes`: comma-separated `addr=value` pairs in hex (optional
/// `0x`); a token without `=` means `value=0` (documented shorthand). Never
/// panics or silently coerces malformed values to zero.
fn parse_writes(s: &str) -> Result<Vec<(u32, u32)>, String> {
    if s.trim().is_empty() {
        return Err("empty write list".into());
    }
    let mut out = Vec::new();
    for (idx, part) in s.split(',').enumerate() {
        let w = part.trim();
        if w.is_empty() {
            return Err(format!("empty write token #{} (stray comma?)", idx + 1));
        }
        let (a, v) = match w.split_once('=') {
            Some((a, v)) => (a, v),
            None => (w, "0"),
        };
        if v.contains('=') {
            return Err(format!("too many '=' in write '{w}'"));
        }
        let addr = parse_hex_u32(a, "address", w)?;
        let val = parse_hex_u32(v, "value", w)?;
        out.push((addr, val));
    }
    Ok(out)
}

fn parse_writes_or_exit(s: &str) -> Vec<(u32, u32)> {
    parse_writes(s).unwrap_or_else(|e| {
        eprintln!("falcgen synth: --writes: {e}");
        std::process::exit(2);
    })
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
    custom_gate_writes: bool,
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
    if family == "tu102" && writes.len() > 10 && !gate_desc.starts_with("cmp40hx") {
        let level = if writes.len() <= 328 {
            "FIELD-PROVEN (attempt10: depth-328 completed, CANARY-PRE a=0xc0de101d = the last cycle value - silicon has no write-count wall; 328 is the geometric bound, the pitch grid must end below the primary window at 0xF910; the INTERP still stalls past ~pitch 30, a known model gap documented in tests/chain_replay.rs)"
        } else {
            "UNPROVEN: past the 328-pitch geometric bound - exceeding it needs the secondary-base re-pivot, a separate design step (docs/pivot-research.md)"
        };
        m.push_str(&format!("  extension: {} writes on the pitch grid - {level}\n", writes.len().saturating_sub(10)));
    }
    m.push_str("  preconditions:\n");
    m.push_str("    - cold FEAT PLM write-enable nibble [7:4] must read 8 (0 = professional template: the payload write cannot latch, issue #237)\n");
    if gate_desc.starts_with("cmp40hx") {
        m.push_str("    - CMP 40HX only (10de:1f0b; the loader's cmp_gen3 identity gate refuses every other device with zero writes)\n");
        m.push_str("    - full-unlock (SS+Gen3) six-write payload: FEAT_PLM open + three Gen3 gates open + WPR2_HI/LO down; no SS0/SS1 and no FEAT close in payload\n");
        m.push_str("    - loader after payload: writes SS0/SS1 host-side under open FEAT_PLM (existing selector phase), closes FEAT_PLM to stock 0xffffff8f with read-back, then runs the fuse-shadow host phase: BAR ready, three gates open, FUSE_CTRL IDLE/CMD=0, FUSE_WDATA=0; never writes FUSE_WDATA / never issues CMD_WRITE; snaps + restores shadows, clears the three Gen3 disable shadows, applies Gen3 policy + TLS, verifies read-back, closes the three gates. Deferred in this cut: FLOORSWEEP_PLM (+2 SM/TPC), RT/TTU, SM speed-select, DEVID swap\n");
        m.push_str("    - interp replay verifies six writes in order + terminal leaves FEAT + the three gates open (does not touch them); FIELD-UNPROVEN pending 10de:1f0b silicon\n");
    }
    match (family, gate_desc.starts_with("bar1")) {
        ("tu102", _) => {
            m.push_str("    - Turing handoff: the relock tail is proven on TU102 only (#103/#240); note the relock already writes factory 0xffffff8f (the 0xffffffef readback is silicon stickiness, board-variable)\n");
        }
        ("tu11x", _) => {
            m.push_str("    - TU11x standard golden (56e5addb…): four-gate payload (DEBUGCTRL_PLM/FLOORSWEEP_PLM/XVE_B_PLM/XP3G_PLM0) on the proven $r3 + write-only 0xD27 lane; downstream cmp30hx-unlocker standard flow: host volatile fuse-shadow (Row-0/1 re-sense, 3 Gen3 disables + 7 SM_SPEED_SELECT cleared), XVE/XP policy + TLS, four PLM gates left OPEN, restore stock signature, clean post-Gen3 FLR (30-series-isomorphic acceptance) before Windows handoff\n");
        }
        ("ga102", _) => {
            if gate_desc.starts_with("aon-all") {
                m.push_str("    - GA102 default 44-write PLM-only AON golden: 10 core PLM gates (FEAT_PLM/FEAT_PLM_0, XVE C/D4/ED0/D0, XVE_B/fe4/D8/ff4) + 34 AON completeness/research PLM gates (FEAT tail 0x823b00..1c incl. 0x823b04 GFX_SPEED_SELECT, 0x823b08 KFUSE, 0x823b0c+0x823b10 GPC reshift, 0x823b18 MEMQUAL, 0x823b1c SECURITY_MONITOR (0x823b14 stock-open omitted), XP3G_PHY 0x8e1b0..ec, PTRIM_SYS 8, NV_P2P 0x13affc, PTRIM_GPC 0x136ff0, PMGR 0x00e5c4); all writes are PLM gates <- 0xffffffff
");
                m.push_str("    - no non-PLM value writes in the payload (#686): SS0/SS1 and Quadro are host-written behind the opened FEAT_PLM (so quadro=false / \tx-no-quadro.txt is authoritative), and the former PBUS witness 0x1480=0xc0de7778 was dropped
");
                m.push_str("    - value writes remain opt-in: no SRIOV/ARI unhide (0x8871c), no TotalVFs (0x88ce4), no ReBAR cap CFG_DCC (0x88dcc), no ECC overrides, no row-remap value (0x823824); MSI-X needs no payload
");
                m.push_str("    - expected execution proof: all 44 PLM gates read back (0xffffffff, except 0x823b00 reads 0x00004bff with upper source-enable mask preserved); SS0/SS1/Quadro read back after the host selector phase; post-FLR survival is the AON verdict
");
                m.push_str("    - historical reference: #660 silicon-verified the superseded 42-write image 136f4a1d... (witness 0xc0de7778, 40/42 exact readback; 0x8e1dc XP3G_PHY closed in-OS after Windows init); the 44-write PLM-only chain awaits its own readback
");
            } else {
                m.push_str("    - GA10x verdict is the wait-PLM flip; SS0=0x88888888 / SS1 low nibble 8 are HOST-side writes after the flip\n");
            }
        }
        ("ad102", true) => {
            m.push_str("    - AD102 BAR1: host CYA/CFG writes are dropped even with the PLMs open; the SEC2 payload writes are the only proven path (eight-card evidence)\n");
            m.push_str("    - verify post-FLR: the four target readbacks plus ReBAR-capability consistency\n");
        }
        ("ad102", false) => {
            if gate_desc.starts_with("ss ad102") {
                m.push_str("    - Ada default verdict: FEAT_PLM + XVE_PLM (0x88ff4) + RECONFIG_PLM (0x8200d8) + FEAT_PLM_0 (0x823800) + XVE_D4_PLM (0x88fec) + XVE_D0_PLM (0x88fe8) read back 0xffffffff + SEC2 mailbox0 marker 0x67b00001; WPRCFG/FBPA/WPR stay stock (informational)\n");
                m.push_str("    - exact combined FEAT+XVE+RECONFIG+FEAT_PLM_0+XVE_D4+XVE_D0 six-gate chain is the 2027-01-02 default; MSI-X unhide is host-side and needs no payload gate; regenerate the stick after payload updates\n");
            } else {
                m.push_str("    - legacy Ada four-write chain (44c36b2d…): historical gpu-unlock-ada reference only; the current loader requires the six-gate default payload\n");
            }
        }
        _ => {}
    }
    if !proven {
        if custom_gate_writes {
            m.push_str("    - UNPROVEN: custom --writes operands supplied under a gate lane; the gate grammar's field evidence does not establish this exact chain (simulation-validated only)\n");
        } else {
            m.push_str("    - UNPROVEN: simulation-validated only; no hardware evidence exists for this construction\n");
        }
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

/// Full static IMEM listing (the falcon's Harvard IMEM is read-only at
/// runtime - it never changes, so it is dumped once, not per step).
fn dump_imem(w: &mut dyn Write, buf: &[u8]) {
    for insn in decode::decode_linear(buf, 0, isa::FUC5_CRYPT) {
        if insn.is_unknown() {
            let _ = writeln!(w, "{:06x} n={} {} [unknown: {}]", insn.pos, insn.oplen, insn.render(),
                insn.unknown.iter().map(|b| format!("{b:02x}")).collect::<String>());
        } else {
            let _ = writeln!(w, "{:06x} n={} {}", insn.pos, insn.oplen, insn.render());
        }
    }
}

/// Full DMEM hex dump (16 bytes/line, offset + hex + ASCII).
fn dump_dmem(w: &mut dyn Write, dmem: &[u8]) {
    for (i, chunk) in dmem.chunks(16).enumerate() {
        let hex = chunk.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ");
        let ascii = chunk.iter().map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { '.' }).collect::<String>();
        let _ = writeln!(w, "{:06x}  {:<47}  |{ascii}|", i * 16, hex);
    }
}

/// Fold the fuse-window IO triplets (FUSEADDR 0x1c100 / FUSEDATA 0x1c200 /
/// FUSECTRL 0x1c000) into logical PRI writes, in chain order.
fn fold_writes(iw: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 2 < iw.len() {
        if iw[i].0 == 0x1C100 && iw[i + 1].0 == 0x1C200 && iw[i + 2].0 == 0x1C000 {
            out.push((iw[i].1, iw[i + 1].1));
            i += 3;
        } else {
            i += 1;
        }
    }
    out
}

/// `falcgen sim --family <16|20|30|40> --payload <file>`: run the family's
/// decrypted booter against a payload and print the WHOLE falcon execution
/// - static IMEM listing, initial DMEM, per-step assembly + all 16 GPRs +
/// flags + preds + every DMEM write / IO read-write delta, then the final
/// DMEM and the decoded PRI write chain. Two lanes:
///   * chain-replay (default): the payload is preloaded at DMEM 0x600 and
///     execution starts at the detected grammar's hijack entry - the
///     complete payload walk from entry to halt (green on all four families).
///   * --full-flow: execution starts at the SEC entry (VA 0x100) with the
///     TU102 meta/fuse/mailbox seed and the payload delivered through the
///     signature DMA - the stock booter flow into the hijack. The TU102
///     model's documented boundary (expected-values status=1) and the
///     other families' unseeded flow are reported honestly, not hidden.
fn cmd_sim(args: &[String]) {
    let mut family_arg: Option<String> = None;
    let mut payload_path: Option<String> = None;
    let mut sec_dir: Option<String> = None;
    let mut steps: Option<u64> = None;
    let mut out: Option<String> = None;
    let mut brk: Option<u32> = None;
    let mut full_flow = false;
    let mut no_imem = false;
    let mut no_dmem_dump = false;
    let mut start_pc: Option<u32> = None;
    let mut start_sp: Option<u32> = None;
    let mut o_r0: Option<u32> = None;
    let mut o_r1: Option<u32> = None;
    let mut o_r3: Option<u32> = None;
    let mut o_r9: Option<u32> = None;
    let mut params: Vec<(u32, u32)> = Vec::new();
    let mut stalls: Vec<u32> = Vec::new();
    let mut stall_reads_after: Option<u32> = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--family" => {
                family_arg = Some(it.next().expect("--family value").to_string())
            }
            "--payload" => payload_path = Some(it.next().expect("--payload value").to_string()),
            "--sec-dir" => sec_dir = Some(it.next().expect("--sec-dir value").to_string()),
            "--steps" => steps = Some(parse_num(it.next().expect("--steps value"))),
            "--out" => out = Some(it.next().expect("--out value").to_string()),
            "--break" => brk = Some(parse_num(it.next().expect("--break value")) as u32),
            "--full-flow" => full_flow = true,
            "--no-imem" => no_imem = true,
            "--no-dmem-dump" => no_dmem_dump = true,
            "--start-pc" => start_pc = Some(parse_num(it.next().expect("--start-pc value")) as u32),
            "--start-sp" => start_sp = Some(parse_num(it.next().expect("--start-sp value")) as u32),
            "--r0" => o_r0 = Some(parse_num(it.next().expect("--r0 value")) as u32),
            "--r1" => o_r1 = Some(parse_num(it.next().expect("--r1 value")) as u32),
            "--r3" => o_r3 = Some(parse_num(it.next().expect("--r3 value")) as u32),
            "--r9" => o_r9 = Some(parse_num(it.next().expect("--r9 value")) as u32),
            "--param" => {
                let spec = it.next().expect("--param <id>=<value>");
                let (id, val) = spec
                    .split_once('=')
                    .unwrap_or_else(|| panic!("--param needs <id>=<value>, got '{spec}'"));
                params.push((parse_num(id) as u32, parse_num(val) as u32));
            }
            "--stall" => {
                // issue #286: make a read-type service query (id) never post
                // its doorbell, so the booter's response poll spins forever -
                // the "external ACK never arrives in BOOT_DIRECT" model.
                stalls.push(parse_num(it.next().expect("--stall <id>")) as u32);
            }
            "--stall-reads-after" => {
                // issue #286: stall read-type service submits AFTER the Nth -
                // models the common tail-cascade reads being answered while
                // the stock-completion release path's extra reads starve.
                stall_reads_after = Some(parse_num(it.next().expect("--stall-reads-after <n>")) as u32);
            }
            other => {
                eprintln!("falcgen sim: unknown argument '{other}'");
                std::process::exit(2);
            }
        }
    }
    let family_arg = family_arg.unwrap_or_else(|| {
        eprintln!("falcgen sim: --family <16|20|30|40> required");
        std::process::exit(2);
    });
    let family = family_of(&family_arg).unwrap_or_else(|| {
        eprintln!("falcgen sim: unknown --family '{family_arg}' (16|20|30|40 or tu11x|tu102|ga102|ad102)");
        std::process::exit(2);
    });
    let payload_path = payload_path.unwrap_or_else(|| {
        eprintln!("falcgen sim: --payload <file> required");
        std::process::exit(2);
    });
    let payload = read_file(payload_path.clone());
    let dir = sec_dir
        .or_else(|| std::env::var("FALCGEN_SEC_DIR").ok())
        .unwrap_or_else(|| {
            eprintln!("falcgen sim: --sec-dir <dir> or FALCGEN_SEC_DIR required (the decrypted booter assets; never in git)");
            std::process::exit(2);
        });
    let dir = std::path::PathBuf::from(dir);
    let splice = |img: &str, sec: &str| -> Vec<u8> {
        let i = read_file(dir.join(img).to_string_lossy().into_owned());
        let s = read_file(dir.join(sec).to_string_lossy().into_owned());
        assert!(i.len() > 0x100, "{img} too short for the NS stub");
        let mut b = i[..0x100].to_vec();
        b.extend_from_slice(&s);
        b
    };
    let (booter, booter_path) = match family {
        "tu102" => (read_file(dir.join("TU102_run.bin").to_string_lossy().into_owned()), "TU102_run.bin"),
        "tu11x" => (splice("TU116_image_dbg.bin", "TU116_sec_plain.bin"), "TU116_image_dbg[..0x100]+TU116_sec_plain"),
        "ga102" => (splice("GA102_image_dbg.bin", "GA102_sec_plain.bin"), "GA102_image_dbg[..0x100]+GA102_sec_plain"),
        "ad102" => (splice("AD102_image_dbg.bin", "AD102_sec_plain.bin"), "AD102_image_dbg[..0x100]+AD102_sec_plain"),
        _ => unreachable!(),
    };

    // The trace sink: a file (--out) or stdout, shared with the interpreter.
    let sink: Rc<RefCell<dyn Write>> = match &out {
        Some(path) => Rc::new(RefCell::new(BufWriter::new(
            std::fs::File::create(path).unwrap_or_else(|e| {
                eprintln!("falcgen sim: cannot create {path}: {e}");
                std::process::exit(1);
            }),
        ))),
        None => Rc::new(RefCell::new(BufWriter::new(std::io::stdout()))),
    };

    let mut ip = falcgen::interp::Interp::new();
    ip.trace = true;
    ip.trace_mem = true;
    ip.break_pc = brk;
    ip.stop_after_dma = false;
    ip.out = Some(sink.clone());
    // Secure-service responses (id -> value) for paths that read the
    // mailbox; the chain-replay lane does not run seed_full_flow, so
    // service-dependent terminals (e.g. TU116's 0x7e62 completion with
    // its 0x8e04 table-header read) need an explicit seed.
    for (id, val) in &params {
        ip.param_values.push((*id, *val));
    }
    if !stalls.is_empty() {
        ip.stall_ids = stalls.clone();
        eprintln!(
            "falcgen sim: service STALL armed for id(s) {:?} - a read-type submit on these never posts its doorbell (the booter's response poll spins; PTIMER frozen so no timeout rescue)",
            stalls
        );
    }
    if let Some(n) = stall_reads_after {
        ip.stall_reads_after = n;
        eprintln!(
            "falcgen sim: read-type service submits AFTER the {n}th never post their doorbell (models the stock-completion release path starving while the common cascade reads are answered)"
        );
    }

    let lane;
    let mode;
    if full_flow {
        mode = "full-flow (SEC entry 0x100, TU102 meta/fuse/mailbox seed, payload via signature DMA)";
        ip.max_steps = steps.unwrap_or(50_000_000);
        ip.seed_meta_sig_len(payload.len() as u32);
        ip.host_buffers.push(payload.clone());
        if let Some(pc) = start_pc { ip.pc = pc; }
        if let Some(sp) = start_sp { ip.sp = sp; }
        lane = SimLane { name: "SEC entry", pc: ip.pc, sp: ip.sp, r0: 0, r1: 0, r3: 0, r9: 0 };
    } else {
        if payload.len() < 0xFA00 {
            eprintln!("falcgen sim: chain-replay needs a 64000-byte (0xFA00) payload for grammar detection (got {}); use --full-flow or `run` for other shapes", payload.len());
            std::process::exit(2);
        }
        let det = detect_lane(family, &payload);
        lane = SimLane {
            name: det.name,
            pc: start_pc.unwrap_or(det.pc),
            sp: start_sp.unwrap_or(det.sp),
            r0: o_r0.unwrap_or(det.r0),
            r1: o_r1.unwrap_or(det.r1),
            r3: o_r3.unwrap_or(det.r3),
            r9: o_r9.unwrap_or(det.r9),
        };
        mode = "chain-replay (payload preloaded at DMEM 0x600, start at the hijack entry)";
        ip.max_steps = steps.unwrap_or(5_000_000);
        ip.dmem[0x600..0x600 + payload.len()].copy_from_slice(&payload);
        ip.pc = lane.pc;
        ip.sp = lane.sp;
        ip.regs[0] = lane.r0;
        ip.regs[1] = lane.r1;
        ip.regs[3] = lane.r3;
        ip.regs[9] = lane.r9;
    }

    {
        let mut w = sink.borrow_mut();
        let _ = writeln!(w, "=== falcgen sim ===");
        let _ = writeln!(w, "family:  {family} (--family {family_arg})");
        let _ = writeln!(w, "mode:    {mode}");
        let _ = writeln!(w, "lane:    {}", lane.name);
        let _ = writeln!(w, "booter:  {booter_path} ({} bytes, sha256 {})", booter.len(), falcgen::synth::sha256_hex(&booter));
        let _ = writeln!(w, "payload: {payload_path} ({} bytes, sha256 {})", payload.len(), falcgen::synth::sha256_hex(&payload));
        let _ = writeln!(w, "entry:   pc={:#06x} sp={:#06x} r0={:#010x} r1={:#010x} r3={:#010x} r9={:#010x}", lane.pc, lane.sp, lane.r0, lane.r1, lane.r3, lane.r9);
        let _ = writeln!(w, "steps:   budget {}", ip.max_steps);
        if !params.is_empty() {
            let list = params
                .iter()
                .map(|(i, v)| format!("{i:#x}={v:#x}"))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(w, "params:  {list} (secure-service responses)");
        }
        if !no_imem {
            let _ = writeln!(w, "\n--- IMEM (static, {} bytes; Harvard read-only, dumped once) ---", booter.len());
            dump_imem(&mut *w, &booter);
        }
        if !no_dmem_dump {
            let _ = writeln!(w, "\n--- initial DMEM ({} bytes) ---", ip.dmem.len());
            dump_dmem(&mut *w, &ip.dmem);
        }
        let _ = writeln!(w, "\n--- execution trace (step / pc / asm / r0-r15 / sp / flags / preds; [dmem]/[io-wr]/[io-rd]/[xdma] deltas) ---");
    }

    ip.run(&booter, 0);

    {
        let mut w = sink.borrow_mut();
        let _ = writeln!(w, "\n--- halt ---");
        let _ = writeln!(w, "halted={} reason={} steps={} pc={:#06x} sp={:#06x} xdma_dropped={:#x}",
            ip.halted, ip.exit_reason, ip.steps, ip.pc, ip.sp, ip.xdma_dropped);
        let _ = writeln!(w, "dma copies: {:?}", ip.dma_copies.iter().map(|d| (d.dst, d.len)).collect::<Vec<_>>());
        if !no_dmem_dump {
            let _ = writeln!(w, "\n--- final DMEM ({} bytes) ---", ip.dmem.len());
            dump_dmem(&mut *w, &ip.dmem);
        }
        let decoded = fold_writes(&ip.io_writes);
        let _ = writeln!(w, "\n--- decoded PRI writes (fuse-window triplets folded, chain order): {} ---", decoded.len());
        for (i, (a, v)) in decoded.iter().enumerate() {
            let _ = writeln!(w, "  #{i}: [{a:#010x}] <- {v:#010x}");
        }
        let _ = writeln!(w, "\n--- raw IO writes: {} total ---", ip.io_writes.len());
        for (a, v) in &ip.io_writes {
            let _ = writeln!(w, "  I[{a:#010x}] <- {v:#010x}");
        }
        let _ = w.flush();
    }
    if let Some(path) = &out {
        eprintln!("falcgen sim: trace written to {path}");
    }
}

/// BIP3 devinit 脚本反汇编（Pascal/Maxwell VBIOS BIT 'I' 容器）：
///   falcgen bip3-dis <rom> [--entry 0xNN] [--ram-groups N] [--count N]
/// 默认从 BIT 'I' 主脚本入口（GP104/GP106 VBIOS 的 0x85e1 形状）沿控制流
/// 解码；--entry 覆盖入口。输出 offset + 字节 + 操作数（envydis 风格）。
fn parse_opt_num(args: &mut std::slice::Iter<'_, String>, what: &str) -> u64 {
    let Some(v) = args.next() else {
        eprintln!("falcgen: {what} requires a value");
        std::process::exit(2);
    };
    let v = v.trim();
    let parsed = if let Some(h) = v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
        u64::from_str_radix(h, 16).ok()
    } else {
        v.parse::<u64>().ok()
    };
    match parsed {
        Some(n) => n,
        None => {
            eprintln!("falcgen: bad {what} value {v:?}");
            std::process::exit(2);
        }
    }
}

fn cmd_bip3_dis(args: &[String]) {
    let mut file: Option<String> = None;
    let mut entry: Option<usize> = None;
    let mut ram_groups = 1usize;
    let mut count = 4096usize;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--entry" => entry = Some(parse_opt_num(&mut it, "--entry") as usize),
            "--ram-groups" => {
                let n = parse_opt_num(&mut it, "--ram-groups");
                if !(1..=64).contains(&n) {
                    eprintln!("falcgen: --ram-groups must be 1..=64");
                    std::process::exit(2);
                }
                ram_groups = n as usize;
            }
            "--count" => {
                let n = parse_opt_num(&mut it, "--count");
                if n == 0 || n > 10_000_000 {
                    eprintln!("falcgen: --count must be 1..=10000000");
                    std::process::exit(2);
                }
                count = n as usize;
            }
            _ => file = Some(a.clone()),
        }
    }
    let Some(path) = file else {
        eprintln!("falcgen: bip3-dis needs an input rom (256 KiB VBIOS dump)");
        std::process::exit(2);
    };
    let buf = read_file(path);
    let entry = match entry {
        Some(e) => e,
        None => match falcgen::bip3::devinit_structs(&buf) {
            Some(s) => s.scripts[0],
            None => {
                eprintln!("bip3-dis: no BIT 'I' devinit token in this rom; pass --entry");
                std::process::exit(2);
            }
        },
    };
    match falcgen::bip3::walk(&buf, entry, ram_groups) {
        Ok(rep) => {
            for (i, (off, st)) in rep.steps.iter().enumerate() {
                if i >= count {
                    eprintln!("bip3-dis: stopped at --count {count}");
                    break;
                }
                let prov = match st.prov {
                    falcgen::bip3::Prov::Verified => "",
                    falcgen::bip3::Prov::Nouveau => " [nouveau-sem]",
                    falcgen::bip3::Prov::Inferred => " [inferred]",
                };
                let table = if st.kind == falcgen::bip3::Kind::Table { " [decode-only]" } else { "" };
                println!("{off:06x} n={:<2} {}{prov}{table}", st.size, st.render().replace('\n', "\n         "));
            }
            eprintln!("bip3-dis: {} step(s) from entry {entry:#x}", rep.steps.len());
        }
        Err(e) => {
            eprintln!("bip3-dis: {e}");
            std::process::exit(1);
        }
    }
}

/// BIP3 控制流 walk + 直方图 + 写集 + PR #653 熔丝门裁决：
///   falcgen bip3-walk <rom> [--entry 0xNN] [--ram-groups N]
/// 只读；用于真机重放/镜像车道前的 decode 干跑（直方图里出现 decode-only
/// 类或 inferred 项时，重放必须先补语义或显式放行）。
fn cmd_bip3_walk(args: &[String]) {
    let mut file: Option<String> = None;
    let mut entry: Option<usize> = None;
    let mut ram_groups = 1usize;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--entry" => entry = Some(parse_opt_num(&mut it, "--entry") as usize),
            "--ram-groups" => {
                let n = parse_opt_num(&mut it, "--ram-groups");
                if !(1..=64).contains(&n) {
                    eprintln!("falcgen: --ram-groups must be 1..=64");
                    std::process::exit(2);
                }
                ram_groups = n as usize;
            }
            _ => file = Some(a.clone()),
        }
    }
    let Some(path) = file else {
        eprintln!("falcgen: bip3-walk needs an input rom (256 KiB VBIOS dump)");
        std::process::exit(2);
    };
    let buf = read_file(path);
    let structs = falcgen::bip3::devinit_structs(&buf);
    let entry = match entry {
        Some(e) => e,
        None => match &structs {
            Some(s) => s.scripts[0],
            None => {
                eprintln!("bip3-walk: no BIT 'I' devinit token in this rom; pass --entry");
                std::process::exit(2);
            }
        },
    };
    if let Some(s) = &structs {
        println!("BIT 'I' data @{:#x} script_table={:?} condition_table={:?}",
            s.data, s.script_table.map(|x| format!("{x:#x}")), s.condition_table.map(|x| format!("{x:#x}")));
        println!("scripts: {}", s.scripts.iter().map(|x| format!("{x:#x}")).collect::<Vec<_>>().join(" "));
    }
    match falcgen::bip3::walk(&buf, entry, ram_groups) {
        Ok(rep) => {
            println!("walk: {} steps from entry {:#x}, {} call/jump targets", rep.steps.len(), entry, rep.targets.len());
            println!("histogram:");
            let mut hist: Vec<_> = rep.histogram.iter().collect();
            hist.sort_by_key(|(_, c)| std::cmp::Reverse(*c));
            for (name, c) in hist {
                println!("  {name:<28} {c}");
            }
            let mut table: Vec<&str> = rep
                .steps
                .values()
                .filter(|s| s.kind == falcgen::bip3::Kind::Table)
                .map(|s| s.name)
                .collect();
            table.sort_unstable();
            table.dedup();
            if !table.is_empty() {
                println!(
                    "WARNING: decode-only opcodes present: {} - host replay will refuse when reached",
                    table.join(", ")
                );
            }
            let fuse_writes: Vec<_> = rep
                .writes
                .iter()
                .filter(|(_, a, _, _)| (falcgen::bip3::NV_FUSE_BASE..=falcgen::bip3::NV_FUSE_END).contains(a))
                .collect();
            if !fuse_writes.is_empty() {
                println!("NV_FUSE-block writes:");
                for (name, a, v, rmw) in fuse_writes {
                    let vs = v.map(|x| format!("{x:#010x}")).unwrap_or_else(|| "unknown".to_string());
                    println!("  {name} {a:#010x} <- {vs}{}", if *rmw { " (rmw)" } else { "" });
                }
            }
            let baseline = falcgen::bip3::fuse_baseline(&rep.writes);
            let v = falcgen::bip3::fuse_gate_with_baseline(&rep.writes, &baseline);
            if v.is_empty() {
                println!(
                    "fuse gate: CLEAN (FUSECTRL whitelist + hard gates; {} stock NV_FUSE write(s) accepted as baseline)",
                    baseline.len()
                );
            } else {
                println!("fuse gate: REFUSED");
                for line in v {
                    println!("  {line}");
                }
                std::process::exit(1);
            }
        }
        Err(e) => {
            eprintln!("bip3-walk: {e}");
            std::process::exit(1);
        }
    }
}

fn opt_str(it: &mut std::slice::Iter<'_, String>, cmd: &str, opt: &str) -> String {
    match it.next() {
        Some(v) => v.clone(),
        None => {
            eprintln!("falcgen {cmd}: {opt} requires a value");
            std::process::exit(2);
        }
    }
}

/// Read the live VBIOS image directly through the built-in NVAPI wrapper
/// (no nvoc-cli, no subprocess, no temporary file). The bytes stay in
/// memory for read-only padding analysis; nothing is persisted or logged
/// beyond size/sha256.
fn load_bip3_rom(
    rom_arg: &str,
    gpu_index: Option<usize>,
    gpu_bus: Option<u32>,
) -> Vec<u8> {
    if rom_arg == "auto" || rom_arg == "nvapi" {
        match nvapi_rom::read_live_vbios(gpu_index, gpu_bus) {
            Ok(img) => {
                let bus = img
                    .bus_id
                    .map(|b| format!(", bus {b:#x}"))
                    .unwrap_or_default();
                println!(
                    "rom source: live NVAPI image (gpu {} of {}{}, pci {}, {} bytes at cap {}, sha256 {}; in-memory, no dump written)",
                    img.gpu_index,
                    img.gpu_count,
                    bus,
                    img.pci,
                    img.bytes.len(),
                    img.capacity,
                    falcgen::synth::sha256_hex(&img.bytes)
                );
                img.bytes
            }
            Err(e) => {
                eprintln!("falcgen bip3-gen: direct NVAPI VBIOS extraction failed: {e}");
                std::process::exit(1);
            }
        }
    } else {
        read_file(rom_arg.to_string())
    }
}

fn parse_hex_cli(raw: &str, what: &str) -> u32 {
    let t = raw.trim();
    let digits = t
        .strip_prefix("0x")
        .or_else(|| t.strip_prefix("0X"))
        .unwrap_or(t);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        eprintln!("falcgen bip3-gen: invalid hex {what} {raw:?}");
        std::process::exit(2);
    }
    u32::from_str_radix(digits, 16).unwrap_or_else(|_| {
        eprintln!("falcgen bip3-gen: {what} {raw:?} is out of 32-bit range");
        std::process::exit(2);
    })
}

/// Maximum contiguous ascending writes that fit in `cap` bytes when each
/// instruction is a `0x58` sequence (cost 6+4N, 2<=N<=255) or a 9-byte
/// `0x7A` fallback for a single leftover write.
fn max_compact_writes(cap: usize) -> usize {
    let mut rem = cap;
    let mut n = 0usize;
    while rem >= 14 {
        let vals = std::cmp::min(255, (rem - 6) / 4);
        if vals < 2 {
            break;
        }
        n += vals;
        rem -= 6 + 4 * vals;
    }
    if rem >= 9 {
        n += 1;
    }
    n
}

fn bip3_manifest_text(
    spec: &falcgen::bip3::Bip3PayloadSpec,
    payload_len: usize,
    total_writes: usize,
    restored_shadows: usize,
    hist: &BTreeMap<u8, (&'static str, usize)>,
    sha: &str,
    research_nv_fuse: &[u32],
    fit_summary: Option<&str>,
) -> String {
    let mut m = String::new();
    m.push_str("BIP3 devinit payload manifest (offline artifact; hardware execution is a separately gated decision)\n");
    m.push_str(&format!("  bytes:    {payload_len}\n"));
    m.push_str(&format!("  writes:   {total_writes}\n"));
    m.push_str(&format!("  zero_sense: {}\n", spec.zero_sense));
    m.push_str(&format!("  en_sw:    {}\n", spec.en_sw));
    m.push_str(&format!("  compact:  {}\n", spec.compact));
    m.push_str(&format!("  max_seq_values: {}\n", spec.max_seq_values));
    if let Some(shadows) = &spec.shadows {
        let sh = shadows
            .iter()
            .map(|v| format!("{v:#010x}"))
            .collect::<Vec<_>>()
            .join(", ");
        m.push_str(&format!("  shadows:  {sh}\n"));
        m.push_str(&format!("  shadow_restores: {restored_shadows}\n"));
    }
    if !spec.skip_shadow_addrs.is_empty() {
        let sk = spec
            .skip_shadow_addrs
            .iter()
            .map(|a| format!("{a:#010x}"))
            .collect::<Vec<_>>()
            .join(", ");
        m.push_str(&format!("  skip_shadow: {sk}\n"));
    }
    m.push_str(&format!("  sha256:   {sha}\n"));
    if let Some(fit) = fit_summary {
        m.push_str(&format!("  rom_fit:  {fit}\n"));
    }
    m.push_str("  instructions:\n");
    for (op, (name, count)) in hist {
        m.push_str(&format!("    {name} ({op:#04x}) x{count}\n"));
    }
    if spec.writes.is_empty() {
        m.push_str("  writes_in_order: (none)\n");
    } else {
        m.push_str("  writes_in_order:\n");
        for (addr, val) in &spec.writes {
            m.push_str(&format!("    {addr:#010x} = {val:#010x}\n"));
        }
    }
    if !research_nv_fuse.is_empty() {
        m.push_str("  research_offsets:\n");
        for addr in research_nv_fuse {
            m.push_str(&format!(
                "    {addr:#010x} is inside NV_FUSE but outside the known unlock allowlist\n"
            ));
        }
    }
    m.push_str("  preconditions:\n");
    m.push_str("    - first-principles artifact: only BIP3 opcodes and caller-supplied numeric values, no NVIDIA VBIOS/firmware bytes; --rom is read-only capacity measurement and copies no ROM content (a patched full ROM still contains NVIDIA bytes and must stay out of git)\n");
    m.push_str("    - readback is the only success criterion; decode/return status is not proof\n");
    m.push_str("    - volatile only: fundamental reset/SBR/power cycle restores stock; no flash/OTP writes\n");
    m.push_str("    - FUSECTRL literals restricted to 0x04000000/0x04000003/0x00000000; FUSEADDR/FUSEWDATA/FUSETIME never emitted\n");
    m.push_str("    - no trailing 0x71 DONE; insert via a CALL/DONE seam (the ssdiag patcher adds seams and splits on instruction boundaries)\n");
    m
}

/// Generate a generic Pascal/Maxwell BIP3 devinit payload:
///   falcgen bip3-gen --writes 0x21354=0,0x21414=0 --zero-sense --en-sw \
///         --shadows 1,1,4,1,1,1,1,1 --rom <vbios> --out <file>
/// Arbitrary register offsets and arbitrary write counts are accepted (no
/// fixed write-slot limit; contiguous ascending addresses compact into 0x58
/// sequences automatically, and consecutive runs are split at 255 values).
/// FUSECTRL only allows its three whitelisted literals and the OTP gateway
/// registers (FUSEADDR/FUSEWDATA/FUSETIME_*) are refused.
fn cmd_bip3_gen(args: &[String]) {
    let mut spec = falcgen::bip3::Bip3PayloadSpec::default();
    let mut out: Option<String> = None;
    let mut golden: Option<String> = None;
    let mut rom_path: Option<String> = None;
    let mut gpu_index: Option<usize> = None;
    let mut gpu_bus: Option<u32> = None;
    let mut entry: Option<usize> = None;
    let mut ram_groups = 1usize;
    let mut max_bytes: usize = 0xFFFF;
    let mut inspect = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--writes" => {
                let s = opt_str(&mut it, "bip3-gen", "--writes");
                let ws = parse_writes(&s).unwrap_or_else(|e| {
                    eprintln!("falcgen bip3-gen: --writes: {e}");
                    std::process::exit(2);
                });
                spec.writes.extend(ws);
            }
            "--writes-file" => {
                let path = opt_str(&mut it, "bip3-gen", "--writes-file");
                let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
                    eprintln!("falcgen bip3-gen: cannot read {path}: {e}");
                    std::process::exit(1);
                });
                for (lineno, raw) in text.lines().enumerate() {
                    let line = raw.split('#').next().unwrap_or("").trim();
                    if line.is_empty() {
                        continue;
                    }
                    let ws = parse_writes(line).unwrap_or_else(|e| {
                        eprintln!("falcgen bip3-gen: {path}:{}: {e}", lineno + 1);
                        std::process::exit(2);
                    });
                    spec.writes.extend(ws);
                }
            }
            "--zero-sense" => spec.zero_sense = true,
            "--en-sw" => spec.en_sw = true,
            "--shadows" => {
                let raw = opt_str(&mut it, "bip3-gen", "--shadows");
                let parts: Vec<&str> = raw.split(',').collect();
                if parts.len() != 8 {
                    eprintln!(
                        "falcgen bip3-gen: --shadows needs exactly 8 comma-separated u32 values (got {})",
                        parts.len()
                    );
                    std::process::exit(2);
                }
                let mut vals = [0u32; 8];
                for (i, p) in parts.iter().enumerate() {
                    vals[i] = parse_hex_cli(p, "--shadows value");
                }
                spec.shadows = Some(vals);
            }
            "--skip-shadow" => {
                let v = opt_str(&mut it, "bip3-gen", "--skip-shadow");
                spec.skip_shadow_addrs.push(parse_hex_cli(&v, "--skip-shadow"));
            }
            "--no-compact" => spec.compact = false,
            "--seq-max" => {
                let n = parse_opt_num(&mut it, "--seq-max");
                if !(2..=255).contains(&n) {
                    eprintln!("falcgen bip3-gen: --seq-max must be 2..=255");
                    std::process::exit(2);
                }
                spec.max_seq_values = n as u8;
            }
            "--max-bytes" => {
                let n = parse_opt_num(&mut it, "--max-bytes");
                if n == 0 || n > 0xFFFF {
                    eprintln!(
                        "falcgen bip3-gen: --max-bytes must be 1..=65535 (16-bit BIP3 CALL/JUMP target range)"
                    );
                    std::process::exit(2);
                }
                max_bytes = n as usize;
            }
            "--rom" => rom_path = Some(opt_str(&mut it, "bip3-gen", "--rom")),
            "--gpu" | "--gpu-index" => {
                let n = parse_opt_num(&mut it, "--gpu");
                if n >= 64 {
                    eprintln!("falcgen bip3-gen: --gpu index must be 0..=63");
                    std::process::exit(2);
                }
                gpu_index = Some(n as usize);
            }
            "--gpu-bus" => {
                let n = parse_opt_num(&mut it, "--gpu-bus");
                if n > 0xFF {
                    eprintln!("falcgen bip3-gen: --gpu-bus must be a PCI bus number 0..=0xff");
                    std::process::exit(2);
                }
                gpu_bus = Some(n as u32);
            }
            "--inspect" => inspect = true,
            "--entry" => entry = Some(parse_opt_num(&mut it, "--entry") as usize),
            "--ram-groups" => {
                let n = parse_opt_num(&mut it, "--ram-groups");
                if !(1..=64).contains(&n) {
                    eprintln!("falcgen: --ram-groups must be 1..=64");
                    std::process::exit(2);
                }
                ram_groups = n as usize;
            }
            "--out" => out = Some(opt_str(&mut it, "bip3-gen", "--out")),
            "--golden" => golden = Some(opt_str(&mut it, "bip3-gen", "--golden")),
            other => {
                eprintln!("falcgen bip3-gen: unknown argument {other:?} (see `falcgen --help`)");
                std::process::exit(2);
            }
        }
    }
    if rom_path.is_none() && (entry.is_some() || ram_groups != 1) {
        eprintln!("falcgen bip3-gen: --entry/--ram-groups only apply with --rom");
        std::process::exit(2);
    }
    if gpu_index.is_some() || gpu_bus.is_some() {
        match rom_path.as_deref() {
            Some("auto") | Some("nvapi") => {}
            _ => {
                eprintln!(
                    "falcgen bip3-gen: --gpu/--gpu-bus only apply with --rom nvapi (alias auto)"
                );
                std::process::exit(2);
            }
        }
    }
    if gpu_index.is_some() && gpu_bus.is_some() {
        eprintln!("falcgen bip3-gen: pass only one of --gpu / --gpu-bus");
        std::process::exit(2);
    }
    if inspect {
        let Some(rom_path) = rom_path else {
            eprintln!("falcgen bip3-gen: --inspect requires --rom <vbios>|nvapi");
            std::process::exit(2);
        };
        if !spec.writes.is_empty()
            || spec.shadows.is_some()
            || spec.zero_sense
            || spec.en_sw
            || out.is_some()
            || golden.is_some()
        {
            eprintln!(
                "falcgen bip3-gen: --inspect only measures ROM padding; omit payload/output options"
            );
            std::process::exit(2);
        }
        let rom = load_bip3_rom(&rom_path, gpu_index, gpu_bus);
        match falcgen::bip3::fit_payload_in_rom(&rom, entry, ram_groups, &[]) {
            Ok(fit) => {
                println!(
                    "padding scan: entry {:#x}, {} free 0x71 run(s), {} raw B / {} usable B (4 B seam per used run)",
                    fit.entry,
                    fit.runs.len(),
                    fit.free_bytes,
                    fit.usable_bytes()
                );
                let mut standalone = 0usize;
                let mut compact = 0usize;
                for (s, e) in &fit.runs {
                    let cap = (e - s).saturating_sub(4);
                    let z = cap / 9;
                    let c = max_compact_writes(cap);
                    standalone += z;
                    compact += c;
                    println!(
                        "  {s:#06x}..{e:#06x}: {} B raw, capacity {cap} B -> up to {z} standalone ZM_REG writes or {c} contiguous 0x58 writes",
                        e - s
                    );
                }
                println!(
                    "total: up to {standalone} standalone 9 B writes or {compact} contiguous writes (before zero-sense/en-sw/shadows); 0x58 sequence = 10+4N B, N<=255 per instruction"
                );
            }
            Err(e) => {
                eprintln!("falcgen bip3-gen: rom padding scan: {e}");
                eprintln!(
                    "  (the scan expects a raw Pascal/Maxwell VBIOS with a BIP3 BIT 'I' devinit script)"
                );
                std::process::exit(1);
            }
        }
        return;
    }
    let payload = match falcgen::bip3::build_bip3_payload(&spec) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("falcgen bip3-gen: {e}");
            std::process::exit(2);
        }
    };
    if payload.len() > max_bytes {
        eprintln!(
            "falcgen bip3-gen: payload is {} bytes, exceeding --max-bytes {} (use --no-compact/--max-bytes or fewer writes)",
            payload.len(),
            max_bytes
        );
        std::process::exit(2);
    }
    let restored_shadows = match spec.shadows {
        Some(_) => falcgen::bip3::UNLOCK_SHADOWS
            .iter()
            .filter(|a| !spec.skip_shadow_addrs.contains(a))
            .count(),
        None => 0,
    };
    let total_writes = spec.writes.len()
        + restored_shadows
        + usize::from(spec.en_sw)
        + if spec.zero_sense { 3 } else { 0 };
    let mut hist: BTreeMap<u8, (&'static str, usize)> = BTreeMap::new();
    let mut instrs = 0usize;
    let mut off = 0usize;
    while off < payload.len() {
        let st = match falcgen::bip3::decode_step(&payload, off, 1) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("falcgen bip3-gen: internal payload decode error at {off:#x}: {e}");
                std::process::exit(1);
            }
        };
        hist.entry(st.op)
            .and_modify(|(_, c)| *c += 1)
            .or_insert((st.name, 1));
        instrs += 1;
        off += st.size;
    }
    let sha = falcgen::synth::sha256_hex(&payload);
    println!(
        "payload: {} bytes, {} register write(s), {} instruction(s), sha256 {}",
        payload.len(),
        total_writes,
        instrs,
        sha
    );
    let hs = hist
        .iter()
        .map(|(op, (name, c))| format!("{name} ({op:#04x}) x{c}"))
        .collect::<Vec<_>>()
        .join(", ");
    println!("instructions: {hs}");

    let mut research_nv_fuse: Vec<u32> = Vec::new();
    for (addr, _) in &spec.writes {
        let base = addr & !0x0000_0003;
        if base & 0xE000_0000 == 0
            && (falcgen::bip3::NV_FUSE_BASE..=falcgen::bip3::NV_FUSE_END).contains(&base)
            && !falcgen::bip3::is_unlock_fuse_reg(base)
            && !research_nv_fuse.contains(&base)
        {
            research_nv_fuse.push(base);
        }
    }
    if !research_nv_fuse.is_empty() {
        let addrs = research_nv_fuse
            .iter()
            .map(|a| format!("{a:#010x}"))
            .collect::<Vec<_>>()
            .join(", ");
        println!(
            "note: {} NV_FUSE write(s) outside the known unlock allowlist ({addrs}); arbitrary research offsets are allowed, but the ssdiag patcher fuse gate only accepts them if the stock baseline already contains the identical write",
            research_nv_fuse.len()
        );
    }

    let mut fit_summary: Option<String> = None;
    if let Some(rom_path) = rom_path {
        let rom = load_bip3_rom(&rom_path, gpu_index, gpu_bus);
        match falcgen::bip3::fit_payload_in_rom(&rom, entry, ram_groups, &payload) {
            Ok(fit) => {
                println!(
                    "rom fit: entry {:#x}, {} free 0x71 run(s), {} raw B / {} usable B, {} chunk(s)",
                    fit.entry,
                    fit.runs.len(),
                    fit.free_bytes,
                    fit.usable_bytes(),
                    fit.chunks()
                );
                for (s, e) in &fit.runs {
                    println!(
                        "  padding {s:#06x}..{e:#06x}: {} B raw, {} B usable after 4-byte seam",
                        e - s,
                        (e - s).saturating_sub(4)
                    );
                }
                for (start, poff, len) in &fit.placements {
                    println!(
                        "  chunk @ {start:#06x}: payload [{poff:#x}..{:#x}) {} B",
                        poff + len,
                        len
                    );
                }
                fit_summary = Some(format!(
                    "entry {:#x}, {} run(s), {} chunk(s), raw {} B / usable {} B",
                    fit.entry,
                    fit.runs.len(),
                    fit.chunks(),
                    fit.free_bytes,
                    fit.usable_bytes()
                ));
            }
            Err(e) => {
                eprintln!("falcgen bip3-gen: rom fit: {e}");
                std::process::exit(1);
            }
        }
    }

    if let Some(path) = out {
        std::fs::write(&path, &payload).unwrap_or_else(|e| {
            eprintln!("falcgen bip3-gen: cannot write {path}: {e}");
            std::process::exit(1);
        });
        let manifest = bip3_manifest_text(
            &spec,
            payload.len(),
            total_writes,
            restored_shadows,
            &hist,
            &sha,
            &research_nv_fuse,
            fit_summary.as_deref(),
        );
        let manifest_path = format!("{path}.manifest.txt");
        std::fs::write(&manifest_path, &manifest).unwrap_or_else(|e| {
            eprintln!("falcgen bip3-gen: cannot write {manifest_path}: {e}");
            std::process::exit(1);
        });
        println!("manifest: {manifest_path}");
    }
    if let Some(path) = golden {
        let want = std::fs::read(&path).unwrap_or_else(|e| {
            eprintln!("falcgen bip3-gen: cannot read golden {path}: {e}");
            std::process::exit(1);
        });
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
                        println!(
                            "  diff @ {i:#x}: ours {:02x} want {:02x}",
                            payload[i], want[i]
                        );
                    }
                }
            }
            println!(
                "{} differing byte(s) (length ours {}, golden {}; showing first 8)",
                diffs,
                payload.len(),
                want.len()
            );
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod writes_tests {
    use super::*;

    #[test]
    fn parse_writes_accepts_hex_and_shorthand() {
        assert_eq!(
            parse_writes("0x409650=0xffffffff, 0x1fa828=0").unwrap(),
            vec![(0x409650, 0xffff_ffff), (0x1fa828, 0)]
        );
        assert_eq!(parse_writes("0x10").unwrap(), vec![(0x10, 0)]);
        assert_eq!(
            parse_writes("0X00000001=0X00000002").unwrap(),
            vec![(1, 2)]
        );
    }

    #[test]
    fn parse_writes_rejects_malformed_tokens() {
        for bad in [
            "",
            " ",
            "0x1=0x2,",
            ",0x1=0x2",
            "0x1=0x2,,0x3=0x4",
            "0x1=0x2=0x3",
            "0x1=",
            "=0x2",
            "zz=1",
            "0x1=zz",
            "0x100000000=0",
            "0x1=0x100000000",
        ] {
            assert!(parse_writes(bad).is_err(), "must reject {bad:?}");
        }
    }

    #[test]
    fn manifest_labels_custom_gate_operands_unproven() {
        let writes = [(0x409650, 0xffff_ffff), (0x1fa828, 0)];
        let custom = manifest_text(
            "tu102", "pivot [custom --writes]", &writes, 0, false, true, "deadbeef",
        );
        assert!(custom.contains("custom --writes operands supplied under a gate lane"));
        assert!(custom.contains("UNPROVEN"));
        let plain = manifest_text(
            "tu102", "six", &writes, 0, false, false, "deadbeef",
        );
        assert!(!plain.contains("custom --writes operands supplied"));
        assert!(plain.contains("UNPROVEN: simulation-validated only"));
    }

    #[test]
    fn bip3_manifest_records_writes_and_research_offsets() {
        let spec = falcgen::bip3::Bip3PayloadSpec {
            zero_sense: true,
            en_sw: true,
            writes: vec![
                (falcgen::bip3::OPT_TPC_DISABLE, 0),
                (0x0002_1500, 1),
            ],
            shadows: Some([1, 1, 4, 1, 1, 1, 1, 1]),
            skip_shadow_addrs: vec![falcgen::bip3::UNLOCK_SHADOWS[0]],
            compact: true,
            max_seq_values: 255,
        };
        let mut hist = BTreeMap::new();
        hist.insert(0x7Au8, ("ZM_REG", 3usize));
        hist.insert(0x58u8, ("ZM_REG_SEQUENCE", 1usize));
        let m = bip3_manifest_text(
            &spec,
            100,
            11,
            7,
            &hist,
            "deadbeef",
            &[0x0002_1500],
            Some("entry 0x10, 1 chunk"),
        );
        assert!(m.contains("bytes:    100"));
        assert!(m.contains("zero_sense: true"));
        assert!(m.contains("shadows:  0x00000001, 0x00000001, 0x00000004"));
        assert!(m.contains("skip_shadow: 0x000211f8"));
        assert!(m.contains("ZM_REG (0x7a) x3"));
        assert!(m.contains("0x00021354 = 0x00000000"));
        assert!(m.contains("0x00021500 = 0x00000001"));
        assert!(m.contains("outside the known unlock allowlist"));
        assert!(m.contains("rom_fit:  entry 0x10, 1 chunk"));
        assert!(m.contains("readback is the only success criterion"));
        assert_eq!(parse_hex_cli("0x1f", "test"), 0x1f);
        assert_eq!(parse_hex_cli("DEADbeef", "test"), 0xDEAD_BEEF);
        // Capacity estimates: 9 B standalone vs 10+4N contiguous sequence.
        assert_eq!(max_compact_writes(0), 0);
        assert_eq!(max_compact_writes(8), 0);
        assert_eq!(max_compact_writes(9), 1);
        assert_eq!(max_compact_writes(13), 1);
        assert_eq!(max_compact_writes(14), 2);
        assert_eq!(max_compact_writes(96), 22); // 6+4*22 = 94
        assert_eq!(max_compact_writes(123), 29); // 6+4*29 = 122
        assert_eq!(max_compact_writes(1026), 255); // one full 0x58 sequence
        assert_eq!(max_compact_writes(1035), 256); // 255 + one 9 B ZM_REG
    }
}
