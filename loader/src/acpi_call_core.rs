//! AML method-body call-site walker for L1 call-edge surgery.
//!
//! Design: docs/acpi-patch-fine-grained-surgery.md. The loader resolves an
//! `edit call CALLEE in CALLER [via SEG] ...` descriptor line to a
//! standalone zero-argument MethodInvocation statement inside CALLER's
//! body and replaces only that statement's NameString bytes with same-
//! length NoOp bytes. The original rail-cut method body is left intact
//! for explicit paths (`_EJ0`/WMI eject).
//!
//! Fail-closed discipline: the walker parses the whole caller body as an
//! AML TermList (statements, predicates, nested packages, method arity
//! from local Method definitions + ExternalOp declarations). Unknown
//! opcodes, truncated packages, unresolved standalone calls, arity
//! conflicts and body leftovers all refuse the locator; a call is
//! reported only after it resolves to a declared/defined zero-arg method
//! in statement position. Expressions and SuperName references never
//! produce call sites.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

use super::{Container, Method, ScanError, TableScan, MAX_PATH_SEGS};

const MAX_NS_ENTRIES: usize = 65536;
const MAX_CALL_SITES: usize = 256;
const MAX_PARSE_DEPTH: usize = 48;
const EXTERNAL_OP: u8 = 0x15;

/// One resolved standalone zero-arg call statement in a method body.
/// `root`/`parents`/`segs` are diagnostic/test fields (the patch path
/// only needs start/end + callee/via).
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct CallSite {
    /// Absolute table offsets of the call statement's NameString bytes.
    pub start: usize,
    pub end: usize,
    /// Final NameSeg (the invoked method name).
    pub callee: String,
    /// NameSegs before `callee` present in the call's NamePath (e.g.
    /// `PEGP` in `^PC00.PEG1.PEGP._OFF`). Used for `via SEG` filtering.
    pub via: Vec<String>,
    pub root: bool,
    pub parents: usize,
    pub segs: Vec<String>,
    /// Canonical namespace path of the resolved callee method (across the
    /// local Method definitions + ExternalOp declarations). Used by the
    /// arm_seg auto planner to match calls to a classified target path.
    pub resolved_path: Vec<String>,
}

/// One resolved method invocation edge (call-graph edge), including
/// expression/argument calls that are not patchable standalone statements.
#[derive(Debug, Clone)]
pub struct MethodCallScan {
    pub calls: Vec<CallSite>,
    pub edges: Vec<Vec<String>>,
    /// Unpatchable invocation edges (expression/argument calls resolved in
    /// this method): (callee path, NameString start, NameString end).
    pub unpatchable: Vec<(Vec<String>, usize, usize)>,
}

/// A patchable standalone zero-arg call site plus the canonical path of
/// its enclosing caller method (arm_seg planner input).
#[derive(Debug, Clone)]
pub struct MethodCallSite {
    pub caller_path: Vec<String>,
    pub call: CallSite,
}

#[derive(Debug, Clone)]
pub(crate) struct NameParts {
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) root: bool,
    pub(crate) parents: usize,
    pub(crate) segs: Vec<String>,
    pub(crate) is_null: bool,
}

fn is_name_lead(c: u8) -> bool {
    (0x41..=0x5A).contains(&c) || c == 0x5F
}

fn is_name_char(c: u8) -> bool {
    is_name_lead(c) || (0x30..=0x39).contains(&c)
}

fn is_name_seg(s: &[u8]) -> bool {
    s.len() == 4 && is_name_lead(s[0]) && s[1..].iter().all(|&c| is_name_char(c))
}

pub(crate) fn is_name_start(x: u8) -> bool {
    is_name_lead(x) || x == 0x5C || x == 0x5E || x == 0x2E || x == 0x2F
}

pub(crate) fn parse_name_parts(b: &[u8], off: usize) -> Option<NameParts> {
    let start = off;
    let mut o = off;
    let root = *b.get(o)? == 0x5C;
    if root {
        o += 1;
    }
    let mut parents = 0usize;
    while *b.get(o)? == 0x5E {
        parents += 1;
        o += 1;
        if parents > MAX_PATH_SEGS {
            return None;
        }
    }
    let lead = *b.get(o)?;
    if lead == 0x00 {
        return Some(NameParts {
            start,
            end: o + 1,
            root,
            parents,
            segs: Vec::new(),
            is_null: true,
        });
    }
    let mut segs: Vec<String> = Vec::new();
    if lead == 0x2E {
        o += 1;
        for i in 0..2 {
            let s = b.get(o + 4 * i..o + 4 * i + 4)?;
            if !is_name_seg(s) {
                return None;
            }
            segs.push(String::from_utf8_lossy(s).into_owned());
        }
        o += 8;
    } else if lead == 0x2F {
        o += 1;
        let n = *b.get(o)? as usize;
        if n == 0 || n > MAX_PATH_SEGS {
            return None;
        }
        o += 1;
        for i in 0..n {
            let s = b.get(o + 4 * i..o + 4 * i + 4)?;
            if !is_name_seg(s) {
                return None;
            }
            segs.push(String::from_utf8_lossy(s).into_owned());
        }
        o += 4 * n;
    } else {
        let s = b.get(o..o + 4)?;
        if !is_name_seg(s) {
            return None;
        }
        segs.push(String::from_utf8_lossy(s).into_owned());
        o += 4;
    }
    if o > b.len() {
        return None;
    }
    Some(NameParts {
        start,
        end: o,
        root,
        parents,
        segs,
        is_null: false,
    })
}

/// Split a flattened definition name (`\A.B`, `^A`, `^^A.B`) into
/// (rooted, parent-prefix depth, NameSegs).
pub(crate) fn split_name_str(name: &str) -> (bool, usize, Vec<String>) {
    let mut rest = name;
    let abs = match rest.strip_prefix('\\') {
        Some(r) => {
            rest = r;
            true
        }
        None => false,
    };
    let mut parents = 0usize;
    while let Some(r) = rest.strip_prefix('^') {
        parents += 1;
        rest = r;
    }
    let segs: Vec<String> = rest
        .split('.')
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    (abs, parents, segs)
}

/// Apply a definition name's `^` parent prefixes to a container scope path,
/// then append its own NameSegs. Rooted names start from the namespace root.
fn definition_path(
    container_segs: Vec<String>,
    abs: bool,
    parents: usize,
    segs: &[String],
) -> Result<Vec<String>, &'static str> {
    let mut path = if abs { Vec::new() } else { container_segs };
    if parents > path.len() {
        return Err("parent prefix above root");
    }
    for _ in 0..parents {
        path.pop();
    }
    if path.len() + segs.len() > MAX_PATH_SEGS {
        return Err("method path cap");
    }
    path.extend(segs.iter().cloned());
    Ok(path)
}

fn is_container_kind(kind: &str) -> bool {
    matches!(kind, "Scope" | "Device" | "Processor" | "PowerRes" | "ThermalZone")
}

/// Raw-container scope chain fallback. Existing strict/tail container
/// discovery can drop a whole Device when the DSDT degrades; the raw
/// scan still carries the enclosing Scope/Device pair (VDOF on Y9000K:
/// `\_SB.PC00` -> VMD0 -> VDOF). Only used when chain_for is empty.
pub(crate) fn raw_scope_chain_for_checked(
    t: &TableScan,
    off: usize,
) -> (Vec<Container>, bool) {
    let valid = |i: usize| -> bool { !t.raw_bad.get(i).copied().unwrap_or(false) };
    let mut cands: Vec<usize> = t
        .raw_objs
        .iter()
        .enumerate()
        .filter(|(i, c)| {
            valid(*i)
                && is_container_kind(c.kind)
                && c.start <= off
                && off < c.end
                && c.start <= c.end
        })
        .map(|(i, _)| i)
        .collect();
    if cands.is_empty() {
        return (Vec::new(), false);
    }
    // Innermost first: largest start, then smallest span.
    cands.sort_by(|&a, &b| {
        let ca = &t.raw_objs[a];
        let cb = &t.raw_objs[b];
        cb.start
            .cmp(&ca.start)
            .then_with(|| (ca.end - ca.start).cmp(&(cb.end - cb.start)))
    });
    let mut chain: Vec<Container> = Vec::new();
    let mut truncated = false;
    let mut cur_i: usize = cands[0];
    for step in 0..MAX_PATH_SEGS {
        chain.push(t.raw_objs[cur_i].clone());
        let cur = &t.raw_objs[cur_i];
        let mut best: Option<usize> = None;
        for (i, c) in t.raw_objs.iter().enumerate() {
            if !valid(i) || !is_container_kind(c.kind) {
                continue;
            }
            // Properly enclosing span (strictly larger and containing it).
            let encloses = c.start <= cur.start && cur.end <= c.end
                && (c.start < cur.start || c.end > cur.end);
            if !encloses {
                continue;
            }
            if best
                .map(|b| (c.end - c.start) < (t.raw_objs[b].end - t.raw_objs[b].start))
                .unwrap_or(true)
            {
                best = Some(i);
            }
        }
        match best {
            Some(p) => {
                if step + 1 == MAX_PATH_SEGS {
                    truncated = true;
                    break;
                }
                cur_i = p;
            }
            None => break,
        }
    }
    (chain, truncated)
}

pub(crate) fn raw_scope_chain_for(t: &TableScan, off: usize) -> Vec<Container> {
    raw_scope_chain_for_checked(t, off).0
}

pub(crate) fn method_container_segs(t: &TableScan, m: &Method) -> Vec<String> {
    let chain = t.chain_for(m.op_off);
    let mut segs = TableScan::chain_segs(&chain);
    if segs.is_empty() {
        let raw = raw_scope_chain_for(t, m.op_off);
        segs = TableScan::chain_segs(&raw);
    }
    segs
}

/// Maps canonical method path segments to a bitmask of observed arities
/// (`1u8 << argc`, valid `argc <= 7`). Keeps lookup O(log n) and caps by
/// unique path count, matching Python `MAX_NS_ENTRIES`.
pub(crate) type CallNamespace = BTreeMap<Vec<String>, u8>;

enum NsSource<'a> {
    Owned(CallNamespace),
    Shared(&'a CallNamespace),
}

impl<'a> NsSource<'a> {
    fn as_map(&self) -> &CallNamespace {
        match self {
            NsSource::Owned(m) => m,
            NsSource::Shared(m) => m,
        }
    }
}

/// Full MethodOp scan for call-site resolution. Shared with
/// `TableScan::methods` (one structural hardener + one `MAX_METHODS` =
/// 8192 cap, reconciled 2026-12-16 with the old 1024 classifier cap that
/// truncated real DSDTs - Y9000K DSDT has ~2551 methods). A cap hit is a
/// fail-closed error here and a `methods_truncated` flag on `TableScan`.
pub(crate) fn scan_all_methods(b: &[u8]) -> Result<Vec<Method>, &'static str> {
    let (methods, truncated, opaque_truncated, _data_segs, _named, _named_truncated) =
        super::scan_methods_checked(b);
    if truncated {
        Err("method scan cap")
    } else if opaque_truncated {
        Err("opaque range cap")
    } else {
        Ok(methods)
    }
}

/// Full-path External declarations in this table that are NOT MethodObj
/// (data/field/device objects). A raw MethodOp false-positive can collide
/// with such an object's name (Y9000K: `RD3C` is an IntObj External but a
/// byte pattern inside a buffer looks like Method(RD3C)); those shadowed
/// names must not enter the call namespace or the explicit call graph.
fn nonmethod_external_paths(b: &[u8]) -> BTreeSet<Vec<String>> {
    let mut out: BTreeSet<Vec<String>> = BTreeSet::new();
    let mut off = 36usize;
    while off + 6 <= b.len() {
        if b[off] != EXTERNAL_OP {
            off += 1;
            continue;
        }
        let Some(nr) = parse_name_parts(b, off + 1) else {
            off += 1;
            continue;
        };
        if nr.is_null || !nr.root || nr.parents != 0 || nr.segs.is_empty() {
            off += 1;
            continue;
        }
        let Some(&typ) = b.get(nr.end) else { break };
        let Some(&argc) = b.get(nr.end + 1) else { break };
        if !(typ == 8 && argc <= 7) {
            out.insert(nr.segs);
        }
        off = nr.end + 2;
    }
    out
}

fn is_shadowed(path: &[String], shadow: &BTreeSet<Vec<String>>) -> bool {
    shadow.contains(path)
}

fn insert_ns_entry(
    ns: &mut CallNamespace,
    path: Vec<String>,
    argc: u8,
) -> Result<(), &'static str> {
    if argc > 7 {
        return Err("bad method arity");
    }
    let bit = 1u8 << argc;
    if let Some(mask) = ns.get_mut(&path) {
        *mask |= bit;
        return Ok(());
    }
    if ns.len() >= MAX_NS_ENTRIES {
        return Err("namespace cap");
    }
    ns.insert(path, bit);
    Ok(())
}

fn extend_namespace(
    ns: &mut CallNamespace,
    t: &TableScan,
    methods: &[Method],
    shadow: &BTreeSet<Vec<String>>,
) -> Result<(), &'static str> {
    for m in methods {
        let (abs, parents, msegs) = split_name_str(&m.name);
        if msegs.is_empty() {
            continue;
        }
        let path = definition_path(
            method_container_segs(t, m),
            abs,
            parents,
            &msegs,
        )?;
        if is_shadowed(&path, shadow) {
            continue;
        }
        insert_ns_entry(ns, path, m.flags & 0x07)?;
    }
    let mut off = 36usize;
    while off + 6 <= t.buf.len() {
        if t.buf[off] != EXTERNAL_OP {
            off += 1;
            continue;
        }
        let Some(nr) = parse_name_parts(&t.buf, off + 1) else {
            off += 1;
            continue;
        };
        if nr.is_null || !nr.root || nr.parents != 0 || nr.segs.is_empty() {
            off += 1;
            continue;
        }
        let Some(&typ) = t.buf.get(nr.end) else { break };
        let Some(&argc) = t.buf.get(nr.end + 1) else { break };
        // ObjectType MethodObj == 8; ArgumentCount is 3 bits.
        if typ == 8 && argc <= 7 {
            if !is_shadowed(&nr.segs, shadow) {
                insert_ns_entry(ns, nr.segs, argc)?;
            }
            off = nr.end + 2;
        } else {
            off = nr.end + 2;
        }
    }
    Ok(())
}

fn build_namespace(
    t: &TableScan,
    methods: &[Method],
    shadow: &BTreeSet<Vec<String>>,
) -> Result<CallNamespace, &'static str> {
    let mut ns: CallNamespace = BTreeMap::new();
    extend_namespace(&mut ns, t, methods, shadow)?;
    Ok(ns)
}

/// Build a merged cross-table call namespace for rule-c caller parsing
/// (#507). Unknown callees and conflicting cross-table arities remain
/// strictly fail-closed in `lookup_exact`. Failure isolation is intentionally
/// corpus-wide and fail-closed (mirroring Python `classify_checked`): any
/// single-table method-scan, path, or namespace-cap failure aborts the build
/// and refuses rule-c `GC6I` rather than proceeding with a partial namespace.
pub(crate) fn build_corpus_namespace(tables: &[TableScan]) -> Result<CallNamespace, String> {
    let mut ns: CallNamespace = BTreeMap::new();
    for (j, t) in tables.iter().enumerate() {
        let methods = scan_all_methods(&t.buf).map_err(|e| format!("table {j}: {e}"))?;
        let shadow = nonmethod_external_paths(&t.buf);
        extend_namespace(&mut ns, t, &methods, &shadow).map_err(|e| format!("table {j}: {e}"))?;
    }
    Ok(ns)
}

fn lookup_exact(
    ns: &CallNamespace,
    shadow: &BTreeSet<Vec<String>>,
    path: &[String],
) -> Result<Option<(Vec<String>, u8)>, &'static str> {
    // Enforce the current table's non-method External shadow during lookup so
    // a sibling table's method or MethodObj External cannot reactivate a path
    // shadowed in the table being parsed.
    if is_shadowed(path, shadow) {
        return Ok(None);
    }
    let Some(&mask) = ns.get(path) else {
        return Ok(None);
    };
    if mask == 0 {
        return Ok(None);
    }
    if mask.count_ones() > 1 {
        return Err("conflicting method arity");
    }
    Ok(Some((path.to_vec(), mask.trailing_zeros() as u8)))
}

fn resolve_method(
    ns: &CallNamespace,
    shadow: &BTreeSet<Vec<String>>,
    nr: &NameParts,
    scope: &[String],
) -> Result<Option<(Vec<String>, u8)>, &'static str> {
    if nr.is_null || nr.segs.is_empty() {
        return Ok(None);
    }
    if nr.root {
        return lookup_exact(ns, shadow, &nr.segs);
    }
    if nr.parents > 0 {
        if nr.parents > scope.len() {
            return Err("parent prefix above root");
        }
        let mut path: Vec<String> = scope[..scope.len() - nr.parents].to_vec();
        path.extend(nr.segs.iter().cloned());
        return lookup_exact(ns, shadow, &path);
    }
    // Relative NameString: current scope first, then ancestors.
    for k in 0..=scope.len() {
        let mut path: Vec<String> = scope[..scope.len() - k].to_vec();
        path.extend(nr.segs.iter().cloned());
        if let Some(a) = lookup_exact(ns, shadow, &path)? {
            return Ok(Some(a));
        }
    }
    Ok(None)
}

struct Walker<'a> {
    buf: &'a [u8],
    ns: &'a CallNamespace,
    shadow: &'a BTreeSet<Vec<String>>,
    scope: Vec<String>,
    calls: Vec<CallSite>,
    /// Every resolved method invocation edge, including expression/arg
    /// calls (used for explicit `_EJ*` reachability in arm_seg auto).
    edges: Vec<Vec<String>>,
    /// Unpatchable invocation edges (expression/argument calls), with
    /// locations: (resolved callee path, name start, name end).
    unpatchable: Vec<(Vec<String>, usize, usize)>,
    /// Known non-method object final NameSegs from the table scan.
    known_data: &'a [String],
    /// Names defined inside this method body so far (Name/Alias/Create*).
    local_data: Vec<String>,
    pos: usize,
    /// Q74: executable-expression DwordOp constants collected in
    /// adr_mode (never from Buffer/String/Package data-object payloads).
    consts: Vec<u64>,
    /// Q74: tolerate unresolved expression NameStrings (e.g. CPRA in
    /// Method(_ADR)); only used for _ADR constant extraction, never for
    /// call-graph scanning.
    adr_mode: bool,
    /// Q96: false while parsing structural expression headers (BufferSize,
    /// VarPackage NumElements) so their Dword sizes cannot become _ADR
    /// constants.
    collect_consts: bool,
}

impl<'a> Walker<'a> {
    fn note_local(&mut self, nr: &NameParts) {
        if let Some(last) = nr.segs.last() {
            if !self.local_data.iter().any(|s| s == last) {
                self.local_data.push(last.clone());
            }
        }
    }

    /// Conservatively record NameSeg-shaped tokens in a Field/IndexField/
    /// BankField package as local data names (field units live in the
    /// method-local namespace when declared inside a method).
    fn note_field_pkg(&mut self, mut p: usize, stop: usize) {
        while p + 4 <= stop {
            let s = &self.buf[p..p + 4];
            if is_name_seg(s) {
                let name = String::from_utf8_lossy(s).into_owned();
                if !self.local_data.iter().any(|x| x == &name) {
                    self.local_data.push(name);
                }
            }
            p += 1;
        }
    }

    fn is_known_data(&self, nr: &NameParts) -> bool {
        let Some(last) = nr.segs.last() else { return false };
        self.local_data.iter().any(|s| s == last)
            || self.known_data.iter().any(|s| s == last)
    }

    fn byte(&self, stop: usize) -> Result<u8, &'static str> {
        if self.pos >= stop {
            return Err("unexpected end");
        }
        self.buf.get(self.pos).copied().ok_or("out of table")
    }

    fn skip(&mut self, n: usize, stop: usize) -> Result<(), &'static str> {
        let end = self.pos.checked_add(n).ok_or("overflow")?;
        if end > stop {
            return Err("overrun");
        }
        self.pos = end;
        Ok(())
    }

    /// `at` points at the PkgLength lead byte. Returns (content_start,
    /// package_end) and validates the package stays inside `parent_stop`.
    fn pkg(&self, at: usize, parent_stop: usize) -> Result<(usize, usize), &'static str> {
        let (len, p) = super::pkg_length(self.buf, at).ok_or("bad PkgLength")?;
        if len == 0 {
            return Err("empty PkgLength");
        }
        let end = at.checked_add(len).ok_or("PkgLength overflow")?;
        if end > parent_stop || p > end {
            return Err("PkgLength overrun");
        }
        Ok((p, end))
    }

    fn skip_pkg(&mut self, at: usize, parent_stop: usize) -> Result<(), &'static str> {
        let (_p, end) = self.pkg(at, parent_stop)?;
        self.pos = end;
        Ok(())
    }

    fn parse_string(&mut self, stop: usize) -> Result<(), &'static str> {
        // 0x0D prefix
        self.skip(1, stop)?;
        while self.pos < stop {
            let b = self.buf[self.pos];
            self.pos += 1;
            if b == 0 {
                return Ok(());
            }
        }
        Err("unterminated string")
    }

    fn parse_name_advance(&mut self, stop: usize) -> Result<NameParts, &'static str> {
        let nr = parse_name_parts(self.buf, self.pos).ok_or("bad NameString")?;
        if nr.end > stop {
            return Err("NameString overruns package");
        }
        self.pos = nr.end;
        Ok(nr)
    }

    fn parse_name_invocation(
        &mut self,
        stop: usize,
        depth: usize,
        statement: bool,
    ) -> Result<(), &'static str> {
        if depth >= MAX_PARSE_DEPTH {
            return Err("depth cap");
        }
        let nr = self.parse_name_advance(stop)?;
        let resolved = resolve_method(self.ns, self.shadow, &nr, &self.scope)?;
        match resolved {
            Some((resolved_path, n)) => {
                if n > 7 {
                    return Err("bad method arity");
                }
                if self.edges.len() >= MAX_CALL_SITES {
                    return Err("call graph edge cap");
                }
                self.edges.push(resolved_path.clone());
                let patchable = statement && n == 0;
                if !patchable {
                    if self.unpatchable.len() >= MAX_CALL_SITES {
                        return Err("unpatchable call cap");
                    }
                    self.unpatchable
                        .push((resolved_path.clone(), nr.start, nr.end));
                }
                for _ in 0..n {
                    self.parse_expr(stop, depth + 1)?;
                }
                if patchable {
                    if self.calls.len() >= MAX_CALL_SITES {
                        return Err("call site cap");
                    }
                    let callee = nr.segs.last().cloned().ok_or("empty call name")?;
                    let via = if nr.segs.len() >= 2 {
                        nr.segs[..nr.segs.len() - 1].to_vec()
                    } else {
                        Vec::new()
                    };
                    self.calls.push(CallSite {
                        start: nr.start,
                        end: nr.end,
                        callee,
                        via,
                        root: nr.root,
                        parents: nr.parents,
                        segs: nr.segs,
                        resolved_path,
                    });
                }
                Ok(())
            }
            None => {
                if statement {
                    return Err("unresolved standalone call");
                }
                // Expression-position NameString: only a provably known
                // data/field/local object may be assumed zero-argument
                // data. An unknown name could be a method call with
                // arguments; guessing would misalign the TermList and
                // silently lose edges, so fail closed.
                if self.is_known_data(&nr) || self.adr_mode {
                    Ok(())
                } else {
                    Err("unresolved expression NameString")
                }
            }
        }
    }

    fn parse_super_name(&mut self, stop: usize, depth: usize) -> Result<(), &'static str> {
        if depth >= MAX_PARSE_DEPTH {
            return Err("depth cap");
        }
        let x = self.byte(stop)?;
        match x {
            0x00 | 0x60..=0x6E => {
                self.pos += 1;
                Ok(())
            }
            0x5B => {
                if self.buf.get(self.pos + 1) != Some(&0x31) {
                    return Err("unsupported SuperName ext opcode");
                }
                self.skip(2, stop)
            }
            0x71 => {
                self.pos += 1;
                self.parse_super_name(stop, depth + 1)
            }
            0x83 => {
                self.pos += 1;
                self.parse_super_name(stop, depth + 1)
            }
            0x88 => {
                self.pos += 1;
                self.parse_expr(stop, depth + 1)?;
                self.parse_expr(stop, depth + 1)?;
                self.parse_target(stop, depth + 1)
            }
            _ if is_name_start(x) => {
                self.parse_name_advance(stop)?;
                Ok(())
            }
            _ => Err("unsupported SuperName"),
        }
    }

    fn parse_target(&mut self, stop: usize, depth: usize) -> Result<(), &'static str> {
        let x = self.byte(stop)?;
        if x == 0x00 {
            self.pos += 1;
            Ok(())
        } else {
            self.parse_super_name(stop, depth)
        }
    }

    fn parse_simple_name(&mut self, stop: usize, depth: usize) -> Result<(), &'static str> {
        let x = self.byte(stop)?;
        if (0x60..=0x6E).contains(&x) {
            self.pos += 1;
            Ok(())
        } else if x == 0x5B && self.buf.get(self.pos + 1) == Some(&0x31) {
            self.skip(2, stop)
        } else if is_name_start(x) {
            self.parse_name_advance(stop).map(|_| ())
        } else {
            let _ = depth;
            Err("unsupported SimpleName")
        }
    }

    fn parse_buffer(&mut self, stop: usize, depth: usize) -> Result<(), &'static str> {
        // 0x11 PkgLength BufferSize ByteList
        let at = self.pos + 1;
        let (p, pstop) = self.pkg(at, stop)?;
        self.pos = p;
        let saved = self.collect_consts;
        self.collect_consts = false;
        let res = self.parse_expr(pstop, depth + 1);
        self.collect_consts = saved;
        res?;
        // Remaining raw ByteList bytes are not AML terms.
        self.pos = pstop;
        Ok(())
    }

    fn parse_package(&mut self, stop: usize, depth: usize) -> Result<(), &'static str> {
        // 0x12 PkgLength NumElements PackageElementList
        let at = self.pos + 1;
        let (p, pstop) = self.pkg(at, stop)?;
        self.pos = p;
        self.skip(1, pstop)?; // NumElements ByteData
        while self.pos < pstop {
            let before = self.pos;
            self.parse_data_object(pstop, depth + 1)?;
            if self.pos <= before {
                return Err("package no progress");
            }
        }
        if self.pos != pstop {
            return Err("package overrun");
        }
        Ok(())
    }

    fn parse_var_package(&mut self, stop: usize, depth: usize) -> Result<(), &'static str> {
        // 0x13 PkgLength NumElements(TermArg) PackageElementList
        let at = self.pos + 1;
        let (p, pstop) = self.pkg(at, stop)?;
        self.pos = p;
        let saved = self.collect_consts;
        self.collect_consts = false;
        let res = self.parse_expr(pstop, depth + 1);
        self.collect_consts = saved;
        res?;
        while self.pos < pstop {
            let before = self.pos;
            self.parse_data_object(pstop, depth + 1)?;
            if self.pos <= before {
                return Err("varpackage no progress");
            }
        }
        if self.pos != pstop {
            return Err("varpackage overrun");
        }
        Ok(())
    }

    fn parse_data_object(&mut self, stop: usize, depth: usize) -> Result<(), &'static str> {
        if depth >= MAX_PARSE_DEPTH {
            return Err("depth cap");
        }
        let x = self.byte(stop)?;
        match x {
            0x00 | 0x01 | 0xFF => {
                self.pos += 1;
                Ok(())
            }
            0x0A => self.skip(2, stop),
            0x0B => self.skip(3, stop),
            0x0C => self.skip(5, stop),
            0x0E => self.skip(9, stop),
            0x0D => self.parse_string(stop),
            0x11 => self.parse_package_or_buffer(stop, depth, true),
            0x12 => self.parse_package_or_buffer(stop, depth, false),
            0x13 => self.parse_var_package(stop, depth),
            0x5B if self.buf.get(self.pos + 1) == Some(&0x30)
                || self.buf.get(self.pos + 1) == Some(&0x31)
                || self.buf.get(self.pos + 1) == Some(&0x33) =>
            {
                self.skip(2, stop)
            }
            _ if is_name_start(x) => {
                self.parse_name_advance(stop)?;
                Ok(())
            }
            _ => Err("unsupported package element"),
        }
    }

    fn parse_package_or_buffer(
        &mut self,
        stop: usize,
        depth: usize,
        is_buffer: bool,
    ) -> Result<(), &'static str> {
        // Preserve current opcode dispatch; helper only adds the 0x11
        // branch used by package elements.
        if is_buffer {
            let at = self.pos + 1;
            let (p, pstop) = self.pkg(at, stop)?;
            self.pos = p;
            let saved = self.collect_consts;
            self.collect_consts = false;
            let res = self.parse_expr(pstop, depth + 1);
            self.collect_consts = saved;
            res?;
            self.pos = pstop;
            Ok(())
        } else {
            self.parse_package(stop, depth)
        }
    }

    fn parse_expr(&mut self, stop: usize, depth: usize) -> Result<(), &'static str> {
        if depth >= MAX_PARSE_DEPTH {
            return Err("depth cap");
        }
        let x = self.byte(stop)?;
        if is_name_start(x) {
            return self.parse_name_invocation(stop, depth, false);
        }
        match x {
            0x00 | 0x01 | 0xFF | 0x60..=0x6E => {
                self.pos += 1;
                Ok(())
            }
            0x0A => self.skip(2, stop),
            0x0B => self.skip(3, stop),
            0x0C => {
                if self.pos + 5 > stop {
                    return Err("overrun");
                }
                let v = u32::from_le_bytes(
                    self.buf[self.pos + 1..self.pos + 5]
                        .try_into()
                        .map_err(|_| "bad dword")?,
                ) as u64;
                self.skip(5, stop)?;
                if self.adr_mode && self.collect_consts && !self.consts.contains(&v) {
                    self.consts.push(v);
                }
                Ok(())
            }
            0x0E => self.skip(9, stop),
            0x0D => self.parse_string(stop),
            0x11 => self.parse_buffer(stop, depth),
            0x12 => self.parse_package(stop, depth),
            0x13 => self.parse_var_package(stop, depth),
            // Store(TermArg, SuperName)
            0x70 => {
                self.pos += 1;
                self.parse_expr(stop, depth + 1)?;
                self.parse_super_name(stop, depth + 1)
            }
            // RefOf(SuperName)
            0x71 => {
                self.pos += 1;
                self.parse_super_name(stop, depth + 1)
            }
            // Add/Concat/Subtract/Multiply/ShiftLeft/ShiftRight/And/NAnd/Or/NOr/XOr/ConcatRes/Mod
            0x72 | 0x73 | 0x74 | 0x77 | 0x79 | 0x7A | 0x7B | 0x7C | 0x7D | 0x7E
            | 0x7F | 0x84 | 0x85 => {
                self.pos += 1;
                self.parse_expr(stop, depth + 1)?;
                self.parse_expr(stop, depth + 1)?;
                self.parse_target(stop, depth + 1)
            }
            // Increment/Decrement(SuperName)
            0x75 | 0x76 => {
                self.pos += 1;
                self.parse_super_name(stop, depth + 1)
            }
            // Divide(TermArg, TermArg, Target, Target)
            0x78 => {
                self.pos += 1;
                self.parse_expr(stop, depth + 1)?;
                self.parse_expr(stop, depth + 1)?;
                self.parse_target(stop, depth + 1)?;
                self.parse_target(stop, depth + 1)
            }
            // Not/FindSetLeftBit/FindSetRightBit/ToBuffer/ToDecimalString/ToHexString/ToInteger
            0x80 | 0x81 | 0x82 | 0x96 | 0x97 | 0x98 | 0x99 => {
                self.pos += 1;
                self.parse_expr(stop, depth + 1)?;
                self.parse_target(stop, depth + 1)
            }
            // DerefOf(SuperName)
            0x83 => {
                self.pos += 1;
                self.parse_super_name(stop, depth + 1)
            }
            // SizeOf(SuperName)
            0x87 => {
                self.pos += 1;
                self.parse_super_name(stop, depth + 1)
            }
            // Index(TermArg, TermArg, Target)
            0x88 => {
                self.pos += 1;
                self.parse_expr(stop, depth + 1)?;
                self.parse_expr(stop, depth + 1)?;
                self.parse_target(stop, depth + 1)
            }
            // Match(SearchPkg, MatchOp1(byte), Operand1, MatchOp2(byte), Operand2, StartIndex)
            0x89 => {
                self.pos += 1;
                self.parse_expr(stop, depth + 1)?;
                self.skip(1, stop)?;
                self.parse_expr(stop, depth + 1)?;
                self.skip(1, stop)?;
                self.parse_expr(stop, depth + 1)?;
                self.parse_expr(stop, depth + 1)
            }
            // CreateDWord/Word/Byte/BitField(TermArg, TermArg, NameString)
            0x8A | 0x8B | 0x8C | 0x8D => {
                self.pos += 1;
                self.parse_expr(stop, depth + 1)?;
                self.parse_expr(stop, depth + 1)?;
                let nr = self.parse_name_advance(stop)?;
                self.note_local(&nr);
                Ok(())
            }
            // ObjectType(SuperName)
            0x8E => {
                self.pos += 1;
                self.parse_super_name(stop, depth + 1)
            }
            // CreateQWordField(TermArg, TermArg, NameString)
            0x8F => {
                self.pos += 1;
                self.parse_expr(stop, depth + 1)?;
                self.parse_expr(stop, depth + 1)?;
                let nr = self.parse_name_advance(stop)?;
                self.note_local(&nr);
                Ok(())
            }
            // LAnd/LOr/LEqual/LGreater/LLess(TermArg, TermArg)
            0x90 | 0x91 | 0x93 | 0x94 | 0x95 => {
                self.pos += 1;
                self.parse_expr(stop, depth + 1)?;
                self.parse_expr(stop, depth + 1)
            }
            // LNot(TermArg)
            0x92 => {
                self.pos += 1;
                self.parse_expr(stop, depth + 1)
            }
            // ToString(TermArg, TermArg, Target)
            0x9C => {
                self.pos += 1;
                self.parse_expr(stop, depth + 1)?;
                self.parse_expr(stop, depth + 1)?;
                self.parse_target(stop, depth + 1)
            }
            // CopyObject(TermArg, SimpleName)
            0x9D => {
                self.pos += 1;
                self.parse_expr(stop, depth + 1)?;
                self.parse_simple_name(stop, depth + 1)
            }
            // Mid(TermArg, TermArg, TermArg, Target)
            0x9E => {
                self.pos += 1;
                self.parse_expr(stop, depth + 1)?;
                self.parse_expr(stop, depth + 1)?;
                self.parse_expr(stop, depth + 1)?;
                self.parse_target(stop, depth + 1)
            }
            // ExtOpPrefix
            0x5B => {
                let sub = *self.buf.get(self.pos + 1).ok_or("truncated ext opcode")?;
                match sub {
                    // Revision / Debug / Timer
                    0x30 | 0x31 | 0x33 => self.skip(2, stop),
                    // CondRefOf(SuperName, Target)
                    0x12 => {
                        self.skip(2, stop)?;
                        self.parse_super_name(stop, depth + 1)?;
                        self.parse_target(stop, depth + 1)
                    }
                    // CreateField(TermArg, TermArg, TermArg, NameString)
                    0x13 => {
                        self.skip(2, stop)?;
                        self.parse_expr(stop, depth + 1)?;
                        self.parse_expr(stop, depth + 1)?;
                        self.parse_expr(stop, depth + 1)?;
                        let nr = self.parse_name_advance(stop)?;
                        self.note_local(&nr);
                        Ok(())
                    }
                    // LoadTable(6 TermArg)
                    0x1F => {
                        self.skip(2, stop)?;
                        for _ in 0..6 {
                            self.parse_expr(stop, depth + 1)?;
                        }
                        Ok(())
                    }
                    // Load(NameString, SuperName/Target)
                    0x20 => {
                        self.skip(2, stop)?;
                        self.parse_name_advance(stop)?;
                        self.parse_target(stop, depth + 1)
                    }
                    // Stall / Sleep(TermArg)
                    0x21 | 0x22 => {
                        self.skip(2, stop)?;
                        self.parse_expr(stop, depth + 1)
                    }
                    // Acquire(SuperName, WordData raw 2 bytes)
                    0x23 => {
                        self.skip(2, stop)?;
                        self.parse_super_name(stop, depth + 1)?;
                        self.skip(2, stop)
                    }
                    // Signal(SuperName)
                    0x24 => {
                        self.skip(2, stop)?;
                        self.parse_super_name(stop, depth + 1)
                    }
                    // Wait(SuperName, TermArg)
                    0x25 => {
                        self.skip(2, stop)?;
                        self.parse_super_name(stop, depth + 1)?;
                        self.parse_expr(stop, depth + 1)
                    }
                    // Reset / Release / Unload(SuperName)
                    0x26 | 0x27 | 0x2A => {
                        self.skip(2, stop)?;
                        self.parse_super_name(stop, depth + 1)
                    }
                    // FromBCD / ToBCD(TermArg, Target)
                    0x28 | 0x29 => {
                        self.skip(2, stop)?;
                        self.parse_expr(stop, depth + 1)?;
                        self.parse_target(stop, depth + 1)
                    }
                    // Fatal(ByteData, DWordData, TermArg)
                    0x32 => {
                        self.skip(2, stop)?;
                        self.skip(5, stop)?;
                        self.parse_expr(stop, depth + 1)
                    }
                    // Mutex(NameString, SyncFlags)
                    0x01 => {
                        self.skip(2, stop)?;
                        let nr = self.parse_name_advance(stop)?;
                        self.note_local(&nr);
                        self.skip(1, stop)
                    }
                    // Event(NameString)
                    0x02 => {
                        self.skip(2, stop)?;
                        let nr = self.parse_name_advance(stop)?;
                        self.note_local(&nr);
                        Ok(())
                    }
                    // OpRegion(NameString, RegionSpace, RegionOffset, RegionLen)
                    0x80 => {
                        self.skip(2, stop)?;
                        let nr = self.parse_name_advance(stop)?;
                        self.note_local(&nr);
                        self.skip(1, stop)?;
                        self.parse_expr(stop, depth + 1)?;
                        self.parse_expr(stop, depth + 1)
                    }
                    // Field / IndexField / BankField: opaque PkgLength, but
                    // named field units become local data names.
                    0x81 | 0x86 | 0x87 => {
                        let at = self.pos + 2;
                        let (p, end) = self.pkg(at, stop)?;
                        self.note_field_pkg(p, end);
                        self.pos = end;
                        Ok(())
                    }
                    // Device / Processor / PowerRes / ThermalZone: opaque PkgLength
                    0x82 | 0x83 | 0x84 | 0x85 => {
                        let at = self.pos + 2;
                        self.skip_pkg(at, stop)
                    }
                    // DataRegion(NameString, TermArg, TermArg, TermArg)
                    0x88 => {
                        self.skip(2, stop)?;
                        let nr = self.parse_name_advance(stop)?;
                        self.note_local(&nr);
                        self.parse_expr(stop, depth + 1)?;
                        self.parse_expr(stop, depth + 1)?;
                        self.parse_expr(stop, depth + 1)
                    }
                    _ => Err("unsupported ext opcode"),
                }
            }
            _ => Err("unsupported expr opcode"),
        }
    }

    fn parse_term_obj(&mut self, stop: usize, depth: usize) -> Result<(), &'static str> {
        if depth >= MAX_PARSE_DEPTH {
            return Err("depth cap");
        }
        let x = self.byte(stop)?;
        if is_name_start(x) {
            return self.parse_name_invocation(stop, depth, true);
        }
        match x {
            // Alias(Source, Alias) / Name(NameString, DataRefObject)
            0x06 => {
                self.pos += 1;
                let src = self.parse_name_advance(stop)?;
                let alias = self.parse_name_advance(stop)?;
                let _ = src;
                self.note_local(&alias);
                Ok(())
            }
            0x08 => {
                self.pos += 1;
                let nr = self.parse_name_advance(stop)?;
                self.note_local(&nr);
                self.parse_data_object(stop, depth + 1)
            }
            0x10 | 0x14 => {
                // Scope/Method definitions inside a method body are opaque.
                let at = self.pos + 1;
                self.skip_pkg(at, stop)
            }
            0x15 => {
                self.pos += 1;
                self.parse_name_advance(stop)?;
                self.skip(2, stop)
            }
            // Notify(SuperName, TermArg)
            0x86 => {
                self.pos += 1;
                self.parse_super_name(stop, depth + 1)?;
                self.parse_expr(stop, depth + 1)
            }
            // If(Predicate, TermList)
            0xA0 => {
                self.pos += 1;
                let at = self.pos;
                let (p, pstop) = self.pkg(at, stop)?;
                self.pos = p;
                self.parse_expr(pstop, depth + 1)?;
                self.parse_term_list(pstop, depth + 1)?;
                if self.pos != pstop {
                    return Err("if overrun");
                }
                Ok(())
            }
            // Else(TermList)
            0xA1 => {
                self.pos += 1;
                let at = self.pos;
                let (p, pstop) = self.pkg(at, stop)?;
                self.pos = p;
                self.parse_term_list(pstop, depth + 1)?;
                if self.pos != pstop {
                    return Err("else overrun");
                }
                Ok(())
            }
            // While(Predicate, TermList)
            0xA2 => {
                self.pos += 1;
                let at = self.pos;
                let (p, pstop) = self.pkg(at, stop)?;
                self.pos = p;
                self.parse_expr(pstop, depth + 1)?;
                self.parse_term_list(pstop, depth + 1)?;
                if self.pos != pstop {
                    return Err("while overrun");
                }
                Ok(())
            }
            // Q83A: an unresolved expression NameString in adr_mode may
            // have been a method invocation with arguments; a leftover
            // top-level DwordOp must not become a fake _ADR constant.
            0x0C if self.adr_mode => Err("unconsumed top-level Dword constant"),
            // Continue / Noop / Break / BreakPoint
            0x9F | 0xA3 | 0xA5 | 0xCC => {
                self.pos += 1;
                Ok(())
            }
            // Return(TermArg)
            0xA4 => {
                self.pos += 1;
                self.parse_expr(stop, depth + 1)
            }
            _ => self.parse_expr(stop, depth),
        }
    }

    fn parse_term_list(&mut self, stop: usize, depth: usize) -> Result<(), &'static str> {
        if depth >= MAX_PARSE_DEPTH {
            return Err("depth cap");
        }
        while self.pos < stop {
            let before = self.pos;
            self.parse_term_obj(stop, depth)?;
            if self.pos <= before {
                return Err("term no progress");
            }
        }
        if self.pos != stop {
            return Err("term overrun");
        }
        Ok(())
    }
}

fn method_full_path(t: &TableScan, m: &Method) -> Result<Vec<String>, &'static str> {
    let (abs, parents, msegs) = split_name_str(&m.name);
    if msegs.is_empty() {
        return Err("empty method name");
    }
    definition_path(method_container_segs(t, m), abs, parents, &msegs)
}

fn scan_method_calls(
    t: &TableScan,
    ns: &CallNamespace,
    shadow: &BTreeSet<Vec<String>>,
    m: &Method,
) -> Result<MethodCallScan, &'static str> {
    let (abs, parents, msegs) = split_name_str(&m.name);
    let scope = definition_path(method_container_segs(t, m), abs, parents, &msegs)?;
    if m.body_start > m.body_end || m.body_end > t.buf.len() {
        return Err("bad method body window");
    }
    let mut w = Walker {
        buf: &t.buf,
        ns,
        shadow,
        scope,
        calls: Vec::new(),
        edges: Vec::new(),
        unpatchable: Vec::new(),
        known_data: &t.data_segs,
        local_data: Vec::new(),
        pos: m.body_start,
        consts: Vec::new(),
        adr_mode: false,
        collect_consts: false,
    };
    w.parse_term_list(m.body_end, 0)?;
    if w.pos != m.body_end {
        return Err("method body leftover");
    }
    Ok(MethodCallScan {
        calls: w.calls,
        edges: w.edges,
        unpatchable: w.unpatchable,
    })
}

/// Q85: build the call namespace once per table and scan every
/// Method(_ADR) body with that shared namespace. Returns one entry per
/// `_ADR` method (op_off, parse result). Outer Err is namespace-build
/// failure; per-method parse errors stay in the entry and are surfaced
/// as advisory warnings by the classifier (Q84B).
pub(crate) fn adr_method_consts(
    t: &TableScan,
) -> Result<Vec<(usize, Result<Vec<u64>, &'static str>)>, &'static str> {
    if !t.methods.iter().any(|m| m.name == "_ADR") {
        return Ok(Vec::new());
    }
    let shadow = nonmethod_external_paths(&t.buf);
    let ns = build_namespace(t, &t.methods, &shadow)?;
    let mut out = Vec::new();
    for m in &t.methods {
        if m.name != "_ADR" {
            continue;
        }
        out.push((m.op_off, method_dword_consts_one(t, m, &ns, &shadow)));
    }
    Ok(out)
}

/// Q74/Q83A: parse one Method(_ADR) body structurally against a shared
/// namespace and return its distinct executable-expression DwordOp
/// constants. Data-object payloads are skipped, and an unconsumed
/// top-level DwordOp (e.g. a leftover invocation argument) fails closed.
fn method_dword_consts_one(
    t: &TableScan,
    m: &Method,
    ns: &CallNamespace,
    shadow: &BTreeSet<Vec<String>>,
) -> Result<Vec<u64>, &'static str> {
    if m.body_start > m.body_end || m.body_end > t.buf.len() {
        return Err("bad method body window");
    }
    let (abs, parents, msegs) = split_name_str(&m.name);
    let scope = definition_path(method_container_segs(t, m), abs, parents, &msegs)?;
    let mut w = Walker {
        buf: &t.buf,
        ns,
        shadow,
        scope,
        calls: Vec::new(),
        edges: Vec::new(),
        unpatchable: Vec::new(),
        known_data: &t.data_segs,
        local_data: Vec::new(),
        pos: m.body_start,
        consts: Vec::new(),
        adr_mode: true,
        collect_consts: true,
    };
    w.parse_term_list(m.body_end, 0)?;
    if w.pos != m.body_end {
        return Err("method body leftover");
    }
    Ok(w.consts)
}

fn calls_in_method(
    t: &TableScan,
    ns: &CallNamespace,
    shadow: &BTreeSet<Vec<String>>,
    m: &Method,
) -> Result<Vec<CallSite>, &'static str> {
    Ok(scan_method_calls(t, ns, shadow, m)?.calls)
}

fn method_final_seg(m: &Method) -> String {
    let (_abs, _parents, segs) = split_name_str(&m.name);
    segs.last().cloned().unwrap_or_default()
}

/// One resolved invocation (patchable standalone zero-arg call or
/// unpatchable expression/argument call) attributed to a caller method.
#[derive(Debug, Clone)]
pub struct MethodInvocationSite {
    pub caller_path: Vec<String>,
    pub caller_name: String,
    pub start: usize,
    pub end: usize,
    /// `Some` for a patchable standalone zero-arg call statement.
    pub call: Option<CallSite>,
}

/// Per-table call-graph scan cache: scans methods, shadow Externals and
/// the namespace once, then answers per-method/per-target queries without
/// rescanning the whole table (explicit BFS previously rebuilt all three
/// for every method in the closure).
pub(crate) struct TableCallIndex<'a> {
    pub(crate) t: &'a TableScan,
    methods: Vec<Method>,
    shadow: BTreeSet<Vec<String>>,
    ns: NsSource<'a>,
}

impl<'a> TableCallIndex<'a> {
    fn from_parts(
        t: &'a TableScan,
        corpus_ns: Option<&'a CallNamespace>,
    ) -> Result<Self, String> {
        let methods = scan_all_methods(&t.buf).map_err(String::from)?;
        let shadow = nonmethod_external_paths(&t.buf);
        let ns = match corpus_ns {
            Some(shared) => NsSource::Shared(shared),
            None => NsSource::Owned(build_namespace(t, &methods, &shadow).map_err(String::from)?),
        };
        Ok(Self {
            t,
            methods,
            shadow,
            ns,
        })
    }

    pub(crate) fn new(t: &'a TableScan) -> Result<Self, String> {
        Self::from_parts(t, None)
    }

    pub(crate) fn new_with_corpus_ns(
        t: &'a TableScan,
        corpus_ns: &'a CallNamespace,
    ) -> Result<Self, String> {
        Self::from_parts(t, Some(corpus_ns))
    }

    pub(crate) fn method_path_at(&self, op_off: usize) -> Result<Vec<String>, String> {
        let m = self
            .methods
            .iter()
            .find(|m| m.op_off == op_off)
            .ok_or_else(|| format!("method op @{op_off:#x} not found"))?;
        let path = method_full_path(self.t, m).map_err(String::from)?;
        if is_shadowed(&path, &self.shadow) {
            return Err(format!(
                "method op @{op_off:#x} shadows a non-method External ({})",
                path.join(".")
            ));
        }
        Ok(path)
    }

    pub(crate) fn all_method_paths(&self) -> Vec<Vec<String>> {
        let mut out: Vec<Vec<String>> = Vec::new();
        for m in &self.methods {
            if let Ok(p) = method_full_path(self.t, m) {
                if is_shadowed(&p, &self.shadow) {
                    continue;
                }
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        out
    }

    /// Resolve one canonical method path to its scanned Method header
    /// (explicit-path private-copy planning). Returns Ok(None) when the
    /// path has no definition in this table; multiple matching definitions
    /// fail closed.
    pub(crate) fn method_for_path(
        &self,
        path: &[String],
    ) -> Result<Option<&Method>, String> {
        let Some(last) = path.last() else {
            return Ok(None);
        };
        let mut found: Option<&Method> = None;
        for m in &self.methods {
            if method_final_seg(m) != *last {
                continue;
            }
            let p = method_full_path(self.t, m).map_err(String::from)?;
            if p == path && !is_shadowed(&p, &self.shadow) {
                if found.is_some() {
                    return Err(format!(
                        "ambiguous method definition for {}",
                        path.join(".")
                    ));
                }
                found = Some(m);
            }
        }
        Ok(found)
    }

    pub(crate) fn method_call_scan_by_path(
        &self,
        path: &[String],
    ) -> Result<Option<MethodCallScan>, String> {
        let mut matches: Vec<&Method> = Vec::new();
        for m in &self.methods {
            match method_full_path(self.t, m) {
                Ok(p) if p == path && !is_shadowed(&p, &self.shadow) => matches.push(m),
                _ => {}
            }
        }
        if matches.is_empty() {
            return Ok(None);
        }
        if matches.len() > 1 {
            return Err(format!("ambiguous method definition for {}", path.join(".")));
        }
        scan_method_calls(self.t, self.ns.as_map(), &self.shadow, matches[0])
            .map(Some)
            .map_err(|e| {
                format!(
                    "call scan failed for {}@{:#x}: {e}",
                    path.join("."),
                    matches[0].op_off
                )
            })
    }

    /// Structural call-graph query used by rule-c: find every method body
    /// whose parsed invocation edges resolve to a callee with final NameSeg
    /// `seg`. Raw byte occurrences in strings/buffers never qualify. A
    /// parse failure in one candidate caller is returned in the second
    /// vector instead of aborting the whole query; the caller decides
    /// whether resolved anchored callers make the target safe.
    pub(crate) fn calls_to_final_seg(
        &self,
        seg: &str,
    ) -> Result<(Vec<(usize, Vec<String>)>, Vec<String>), String> {
        let lb = seg.as_bytes();
        if lb.len() != 4 {
            return Err(format!("target {seg} is not a 4-char NameSeg"));
        }
        let needle: [u8; 4] = [lb[0], lb[1], lb[2], lb[3]];
        let mut out: Vec<(usize, Vec<String>)> = Vec::new();
        let mut failures: Vec<String> = Vec::new();
        for m in &self.methods {
            if !self.t.body_has_name(m.body_start, m.body_end, &needle) {
                continue;
            }
            let scan = match scan_method_calls(self.t, self.ns.as_map(), &self.shadow, m) {
                Ok(s) => s,
                Err(e) => {
                    failures.push(format!("caller {}@{:#x} parse failed: {e}", m.name, m.op_off));
                    continue;
                }
            };
            for call in scan.calls {
                if call.resolved_path.last().map(|s| s.as_str()) == Some(seg) {
                    out.push((m.op_off, call.resolved_path));
                }
            }
            for (callee, _start, _end) in scan.unpatchable {
                if callee.last().map(|s| s.as_str()) == Some(seg) {
                    out.push((m.op_off, callee));
                }
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        out.dedup();
        Ok((out, failures))
    }

    /// All invocations resolving to `target_path`: standalone zero-arg
    /// calls (`call = Some`) and expression/argument calls (`call = None`,
    /// unpatchable by the call-edge NoOp primitive).
    pub(crate) fn all_calls_to_path(
        &self,
        target_path: &[String],
    ) -> Result<Vec<MethodInvocationSite>, String> {
        let last = target_path
            .last()
            .ok_or_else(|| String::from("empty target path"))?;
        let lb = last.as_bytes();
        if lb.len() != 4 {
            return Err(format!("target {last} is not a 4-char NameSeg"));
        }
        let needle: [u8; 4] = [lb[0], lb[1], lb[2], lb[3]];
        let mut out: Vec<MethodInvocationSite> = Vec::new();
        for m in &self.methods {
            if !self.t.body_has_name(m.body_start, m.body_end, &needle) {
                continue;
            }
            let caller_path =
                method_full_path(self.t, m).map_err(|e| format!("caller {}: {e}", m.name))?;
            if is_shadowed(&caller_path, &self.shadow) {
                continue;
            }
            let scan = scan_method_calls(self.t, self.ns.as_map(), &self.shadow, m).map_err(|e| {
                format!(
                    "caller {} ({}) parse failed: {e}",
                    m.name,
                    caller_path.join(".")
                )
            })?;
            let caller_name = caller_path.last().cloned().unwrap_or_default();
            for call in scan.calls {
                if call.resolved_path == target_path {
                    out.push(MethodInvocationSite {
                        caller_path: caller_path.clone(),
                        caller_name: caller_name.clone(),
                        start: call.start,
                        end: call.end,
                        call: Some(call),
                    });
                }
            }
            for (callee, start, end) in scan.unpatchable {
                if callee == target_path {
                    out.push(MethodInvocationSite {
                        caller_path: caller_path.clone(),
                        caller_name: caller_name.clone(),
                        start,
                        end,
                        call: None,
                    });
                }
            }
        }
        out.sort_by(|a, b| {
            a.caller_path
                .cmp(&b.caller_path)
                .then(a.start.cmp(&b.start))
                .then(a.end.cmp(&b.end))
        });
        out.dedup_by(|a, b| {
            a.caller_path == b.caller_path
                && a.start == b.start
                && a.end == b.end
                && a.call.is_some() == b.call.is_some()
        });
        Ok(out)
    }

}

impl TableScan {
    /// Enumerate standalone zero-arg call statements in one caller
    /// method. Exposed for diagnostics/tests and future S0 call-graph
    /// scan; `locate_call` is the patch-tier gate on top of this.
    pub fn calls_in_named_method(
        &self,
        caller: &str,
        caller_parent: Option<&str>,
        caller_pick: Option<usize>,
    ) -> Result<Vec<CallSite>, &'static str> {
        let methods = scan_all_methods(&self.buf)?;
        let shadow = nonmethod_external_paths(&self.buf);
        let mut callers: Vec<&Method> = Vec::new();
        for m in &methods {
            // Caller identity is the final NameSeg (rooted/qualified
            // definition names like \_SB_.PR00 match `in PR00`, matching
            // the Python twin). A false MethodOp shadowed by a non-method
            // External declaration never qualifies as a caller.
            if method_final_seg(m) != caller {
                continue;
            }
            if let Ok(p) = method_full_path(self, m) {
                if is_shadowed(&p, &shadow) {
                    continue;
                }
            }
            if let Some(p) = caller_parent {
                let pr = self.container_of(m.op_off);
                let pname = pr
                    .map(|c| {
                        let bare = c.name.trim_start_matches(['\\', '^']);
                        bare.rsplit('.').next().unwrap_or(bare).to_string()
                    })
                    .unwrap_or_default();
                if pname != p {
                    continue;
                }
            }
            callers.push(m);
        }
        let chosen_caller: &Method = match caller_pick {
            Some(n) => callers
                .get(n.checked_sub(1).ok_or("caller-pick out of range")?)
                .copied()
                .ok_or("caller-pick out of range")?,
            None => {
                if callers.len() != 1 {
                    return Err(if callers.is_empty() {
                        "caller method not found"
                    } else {
                        "ambiguous caller; need caller-pick or caller-parent"
                    });
                }
                callers[0]
            }
        };
        let ns = build_namespace(self, &methods, &shadow)?;
        calls_in_method(self, &ns, &shadow, chosen_caller)
    }

    /// Resolve an `edit call` locator to one standalone zero-arg call
    /// NameString span. Caller selection follows the same file-order
    /// pick convention as `locate_method`; ambiguity refuses.
    pub fn locate_call(
        &self,
        callee: &str,
        caller: &str,
        via: Option<&str>,
        caller_parent: Option<&str>,
        caller_pick: Option<usize>,
        pick: Option<usize>,
    ) -> Result<CallSite, ScanError> {
        let calls = self
            .calls_in_named_method(caller, caller_parent, caller_pick)
            .map_err(ScanError::Call)?;
        let mut matched: Vec<CallSite> = Vec::new();
        for c in calls {
            if c.callee != callee {
                continue;
            }
            if let Some(v) = via {
                if !c.via.iter().any(|s| s == v) {
                    continue;
                }
            }
            matched.push(c);
        }
        let site = match pick {
            Some(n) => matched
                .get(n.checked_sub(1).ok_or(ScanError::Call(
                    "call pick out of range",
                ))?)
                .cloned()
                .ok_or(ScanError::Call("call pick out of range"))?,
            None => {
                if matched.len() != 1 {
                    return Err(ScanError::Call(if matched.is_empty() {
                        "no matching call"
                    } else {
                        "ambiguous call; use via or pick"
                    }));
                }
                matched[0].clone()
            }
        };
        Ok(site)
    }

    /// Canonical method path for a MethodOp offset (same namespace path
    /// model as call resolution; raw-container fallback included).
    pub fn method_path_at(&self, op_off: usize) -> Result<Vec<String>, String> {
        TableCallIndex::new(self)?.method_path_at(op_off)
    }

    /// All unique canonical method paths defined in this table (raw
    /// MethodOp scan; malformed/false-positive entries whose path cannot
    /// be resolved are skipped).
    #[cfg(test)]
    pub fn all_method_paths(&self) -> Result<Vec<Vec<String>>, String> {
        Ok(TableCallIndex::new(self)?.all_method_paths())
    }

    /// All invocations resolving to `target_path` (patchable standalone
    /// zero-arg calls and unpatchable expression/argument calls). Candidate
    /// method bodies are parsed fail-closed so arm_seg cannot miss an
    /// expression call edge silently.
    pub fn all_calls_to_path(
        &self,
        target_path: &[String],
    ) -> Result<Vec<MethodInvocationSite>, String> {
        TableCallIndex::new(self)?.all_calls_to_path(target_path)
    }
}
