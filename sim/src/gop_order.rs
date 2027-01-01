//! GOP ordering decision (issue #228 C621E 4x-GA102 handoff dark-screen
//! class): reference matcher + shape tests.
//!
//! `loader/src/gop_order.rs`'s `decide`, `select_console_and_mirrors`,
//! `HideKey`, `parse_hide_line` and `parse_hide` must stay textually
//! identical to the copies here (loader is UEFI-target-only and cannot
//! run host tests; sim is the test bench).
//!
//! Background: LocateHandleBuffer(GOP) order is creation order and every
//! boot-graphics consumer (grub gfxterm, Linux efistub, bootmgr BGA) takes
//! the first handle, sink-blind. A native-GOP rebuild appends the verified
//! console child at the tail, so first-pickers land on headless competitors
//! (the #228 flip). The decision only ever demotes EDID-less competitors of
//! a sink-proven console child; anything ambiguous refuses.

/// One GOP handle in LocateHandleBuffer order: (carries EDID, is the
/// verified console child, is another output of the console card itself).
/// Several monitors on one card give the console child EDID-bearing
/// siblings on the same PCI controller; they are never demoted (demoting
/// one tears the console card's own controller) and their EDID is a
/// second monitor, not an ambiguous topology.
pub type GopEntry = (bool, bool, bool);

#[derive(Debug, PartialEq)]
pub enum OrderDecision {
    /// Already first - nothing to do.
    Noop,
    /// Demote these indices (children to disconnect [+ recreate]) so the
    /// console child sorts first.
    Demote(Vec<usize>),
    /// Gate failed - loud log, no write.
    Refuse(&'static str),
}

/// The four gates as one pure pass over the enumerated order. All writes
/// happen only on `Demote`. A non-console sibling of the console card that
/// precedes the console child cannot be demoted without tearing the console
/// card's own controller, so any such order refuses with zero writes: first-
/// pick consumers may still land on that earlier sibling.
pub fn decide(order: &[GopEntry]) -> OrderDecision {
    let Some(console) = order.iter().position(|&e| e.1) else {
        return OrderDecision::Refuse("verified console child not enumerated");
    };
    if !order[console].0 {
        return OrderDecision::Refuse("console child carries no EDID - sink proof missing");
    }
    if console == 0 {
        return OrderDecision::Noop;
    }
    let mut demote = Vec::new();
    for (i, &(edid, _, sibling)) in order.iter().enumerate() {
        if i == console {
            continue;
        }
        if sibling {
            if i < console {
                return OrderDecision::Refuse(
                    "non-console output of console card precedes console child - first-pick ordering not fixed",
                );
            }
            continue;
        }
        if edid {
            return OrderDecision::Refuse("competitor carries EDID - ambiguous topology, use \\tx-gop-hide.txt");
        }
        demote.push(i);
    }
    if demote.is_empty() {
        return OrderDecision::Noop;
    }
    OrderDecision::Demote(demote)
}

/// Pick the primary console child and any mirror targets from the target
/// card's enumerated GOP children `(lit, has_edid)`.
///
/// Preference: first lit output carrying EDID, else first lit output,
/// else first output carrying EDID (drivers like NVIDIA's UEFI GOP on
/// AD103 leave FrameBufferBase/Size zero until ConnectController/SetMode,
/// so `lit` can be false even with a valid mode and EDID), else index 0.
/// Mirrors are every other output that is lit OR carries EDID: an unlit
/// EDID-bearing output can become live once ConnectController populates the
/// framebuffer, while an unlit EDID-less ghost is never mirrored.
/// Caller ensures `children` is non-empty.
pub fn select_console_and_mirrors(children: &[(bool, bool)]) -> (usize, Vec<usize>, &'static str) {
    let (pick, reason) = children
        .iter()
        .position(|&(lit, edid)| lit && edid)
        .map(|i| (i, "first lit output with EDID"))
        .or_else(|| children.iter().position(|&(lit, _)| lit).map(|i| (i, "first lit output")))
        .or_else(|| {
            children
                .iter()
                .position(|&(_, edid)| edid)
                .map(|i| (i, "no output lit - first output with EDID"))
        })
        .unwrap_or((0, "no output lit or with EDID - first child"));
    let mirrors = children
        .iter()
        .enumerate()
        .filter(|&(i, &(lit, edid))| i != pick && (lit || edid))
        .map(|(i, _)| i)
        .collect();
    (pick, mirrors, reason)
}

/// One `\tx-gop-hide.txt` entry: a PCI location (seg, bus, dev, fun) or a
/// vendor:device pair.
#[derive(Debug, PartialEq)]
pub enum HideKey {
    Bdf(usize, usize, usize, usize),
    DevId(u16, u16),
}

/// Parse one marker line. BDF lines contain a '.' ("bb:dd.f" or
/// "dddd:bb:dd.f", hex); vendor:device lines are exactly one ':' and two
/// 4-hex fields ("vvvv:dddd"). Returns None for anything unrecognized.
pub fn parse_hide_line(line: &str) -> Option<HideKey> {
    let s = line.trim();
    if s.is_empty() || s.starts_with('#') {
        return None;
    }
    if s.contains('.') {
        let (seg, rest) = if s.matches(':').count() == 2 {
            let (a, b) = s.split_once(':')?;
            (usize::from_str_radix(a, 16).ok()?, b)
        } else {
            (0, s)
        };
        let (bus_s, devfun) = rest.split_once(':')?;
        let (dev_s, fun_s) = devfun.split_once('.')?;
        let bus = usize::from_str_radix(bus_s, 16).ok()?;
        let dev = usize::from_str_radix(dev_s, 16).ok()?;
        let fun = usize::from_str_radix(fun_s, 16).ok()?;
        Some(HideKey::Bdf(seg, bus, dev, fun))
    } else {
        let (v, d) = s.split_once(':')?;
        if !v.contains(':') && v.len() <= 4 && d.len() <= 4 {
            let vendor = u16::from_str_radix(v, 16).ok()?;
            let device = u16::from_str_radix(d, 16).ok()?;
            Some(HideKey::DevId(vendor, device))
        } else {
            None
        }
    }
}

/// Parse the whole hide marker: lines, `#` comments, unknown lines skipped
/// (counted by the caller from the returned length).
pub fn parse_hide(raw: &str) -> Vec<HideKey> {
    raw.lines().filter_map(parse_hide_line).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // The #228 flip shape: console child (EDID-bearing) rebuilt last, one
    // EDID-less competitor ahead of it.
    #[test]
    fn flip_demotes_the_headless_competitor() {
        let order = [(false, false, false), (true, true, false)];
        assert_eq!(decide(&order), OrderDecision::Demote(vec![0]));
    }

    #[test]
    fn multiple_competitors_all_demoted() {
        let order = [(false, false, false), (false, false, false), (true, true, false)];
        assert_eq!(decide(&order), OrderDecision::Demote(vec![0, 1]));
    }

    #[test]
    fn console_first_is_a_noop() {
        let order = [(true, true, false), (false, false, false)];
        assert_eq!(decide(&order), OrderDecision::Noop);
    }

    #[test]
    fn competitor_with_edid_refuses_the_whole_operation() {
        // Both heads carry sinks - ambiguous topology, operator must decide
        // via \tx-gop-hide.txt instead of the automatic path.
        let order = [(true, false, false), (true, true, false)];
        assert_eq!(
            decide(&order),
            OrderDecision::Refuse("competitor carries EDID - ambiguous topology, use \\tx-gop-hide.txt")
        );
    }

    #[test]
    fn console_without_edid_refuses() {
        let order = [(false, false, false), (false, true, false)];
        assert_eq!(
            decide(&order),
            OrderDecision::Refuse("console child carries no EDID - sink proof missing")
        );
    }

    #[test]
    fn console_not_enumerated_refuses() {
        let order = [(false, false, false), (true, false, false)];
        assert_eq!(
            decide(&order),
            OrderDecision::Refuse("verified console child not enumerated")
        );
    }

    #[test]
    fn single_gop_console_first_never_writes() {
        let order = [(true, true, false)];
        assert_eq!(decide(&order), OrderDecision::Noop);
    }

    // Two monitors on the console card: the second output carries EDID too.
    // It is a sibling, not an ambiguous competitor - the headless iGPU head
    // ahead of the console is still demoted, the sibling never is.
    #[test]
    fn sibling_output_with_edid_does_not_refuse() {
        let order = [(false, false, false), (true, true, false), (true, false, true)];
        assert_eq!(decide(&order), OrderDecision::Demote(vec![0]));
    }

    // A non-console output of the console card ahead of the console child
    // cannot be demoted without tearing the console card itself. Even if a
    // foreign EDID-less competitor could be demoted, the console still could
    // not become first, so the decision must refuse with zero writes.
    #[test]
    fn sibling_ahead_with_foreign_before_console_refuses() {
        let order = [(true, false, true), (false, false, false), (true, true, false)];
        assert_eq!(
            decide(&order),
            OrderDecision::Refuse(
                "non-console output of console card precedes console child - first-pick ordering not fixed"
            )
        );
    }

    #[test]
    fn sibling_ahead_with_foreign_after_console_refuses() {
        let order = [(false, false, true), (true, true, false), (false, false, false)];
        assert_eq!(
            decide(&order),
            OrderDecision::Refuse(
                "non-console output of console card precedes console child - first-pick ordering not fixed"
            )
        );
    }

    #[test]
    fn only_siblings_ahead_refuses_without_writes() {
        let order = [(false, false, true), (true, true, false), (true, false, true)];
        assert_eq!(
            decide(&order),
            OrderDecision::Refuse(
                "non-console output of console card precedes console child - first-pick ordering not fixed"
            )
        );
    }

    #[test]
    fn foreign_edid_still_refuses_with_siblings_present() {
        let order = [(true, false, false), (true, true, false), (true, false, true)];
        assert_eq!(
            decide(&order),
            OrderDecision::Refuse("competitor carries EDID - ambiguous topology, use \\tx-gop-hide.txt")
        );
    }

    #[test]
    fn hide_lines_parse_both_forms() {
        assert_eq!(parse_hide_line("02:00.0"), Some(HideKey::Bdf(0, 2, 0, 0)));
        assert_eq!(parse_hide_line("0000:af:00.0"), Some(HideKey::Bdf(0, 0xaf, 0, 0)));
        assert_eq!(parse_hide_line("1a03:2000"), Some(HideKey::DevId(0x1a03, 0x2000)));
        assert_eq!(parse_hide_line("10de:2204"), Some(HideKey::DevId(0x10de, 0x2204)));
        assert_eq!(parse_hide_line("  3b:00.0  "), Some(HideKey::Bdf(0, 0x3b, 0, 0)));
    }

    #[test]
    fn hide_lines_skip_comments_blanks_and_garbage() {
        assert_eq!(parse_hide_line("# ASPEED BMC"), None);
        assert_eq!(parse_hide_line(""), None);
        assert_eq!(parse_hide_line("   "), None);
        assert_eq!(parse_hide_line("not-an-id"), None);
        assert_eq!(parse_hide_line("zz:00.0"), None);
    }

    #[test]
    fn hide_marker_parses_lines_and_comments() {
        let raw = "# board BMC VGA\n02:00.0\n\n1a03:2000\n";
        assert_eq!(
            parse_hide(raw),
            vec![HideKey::Bdf(0, 2, 0, 0), HideKey::DevId(0x1a03, 0x2000)]
        );
    }

    #[test]
    fn empty_hide_marker_is_a_refusal_shape_not_a_noop() {
        // The loader refuses an empty usable list loudly ("refusing to
        // guess") - the parse layer just reports zero keys.
        assert!(parse_hide("\n# only comments\n").is_empty());
    }

    #[test]
    fn select_console_and_mirrors_prefers_lit_then_edid() {
        // Single lit child with EDID.
        assert_eq!(select_console_and_mirrors(&[(true, true)]), (0, vec![], "first lit output with EDID"));
        // Unlit EDID-less output before a lit EDID monitor.
        assert_eq!(
            select_console_and_mirrors(&[(false, false), (true, true)]),
            (1, vec![], "first lit output with EDID")
        );
        // Two lit EDID monitors: first is console, second is mirrored.
        assert_eq!(
            select_console_and_mirrors(&[(true, true), (true, true)]),
            (0, vec![1], "first lit output with EDID")
        );
        // Lit output without EDID still outranks an unlit EDID output, and
        // the unlit EDID output is still kept as a mirror target.
        assert_eq!(
            select_console_and_mirrors(&[(false, true), (true, false)]),
            (1, vec![0], "first lit output")
        );
    }

    #[test]
    fn select_console_and_mirrors_includes_unlit_edid_with_lit_primary() {
        // Mixed state: one output reports lit, another has EDID but its
        // framebuffer is populated only after ConnectController. The unlit
        // EDID output must remain a mirror target; an unlit EDID-less ghost
        // must not.
        assert_eq!(
            select_console_and_mirrors(&[(true, true), (false, true)]),
            (0, vec![1], "first lit output with EDID")
        );
        assert_eq!(
            select_console_and_mirrors(&[(true, false), (false, true)]),
            (0, vec![1], "first lit output")
        );
        assert_eq!(
            select_console_and_mirrors(&[(true, true), (false, false)]),
            (0, vec![], "first lit output with EDID")
        );
    }

    #[test]
    fn select_console_and_mirrors_falls_back_to_edid_when_none_lit() {
        // RTX 4080 AD103 UEFI GOP leaves FrameBufferBase/Size zero until
        // ConnectController/SetMode, so every child reads lit=false even
        // with a valid mode and EDID.
        assert_eq!(
            select_console_and_mirrors(&[(false, true), (false, true)]),
            (0, vec![1], "no output lit - first output with EDID")
        );
        assert_eq!(
            select_console_and_mirrors(&[(false, false), (false, true), (false, true)]),
            (1, vec![2], "no output lit - first output with EDID")
        );
        // Never mirror EDID-less ghost outputs when nothing is lit.
        assert_eq!(
            select_console_and_mirrors(&[(false, false), (false, false)]),
            (0, vec![], "no output lit or with EDID - first child")
        );
    }
}
