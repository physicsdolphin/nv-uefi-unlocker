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

use alloc::format;
use alloc::string::String;
use alloc::string::ToString;
use alloc::vec::Vec;

use super::{Container, Method, ScanError, TableScan, MAX_PATH_SEGS};

const MAX_NS_ENTRIES: usize = 8192;
const MAX_ALL_METHODS: usize = 8192;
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
}

/// A patchable standalone zero-arg call site plus the canonical path of
/// its enclosing caller method (arm_seg planner input).
#[derive(Debug, Clone)]
pub struct MethodCallSite {
    pub caller_path: Vec<String>,
    pub caller_name: String,
    pub call: CallSite,
}

#[derive(Debug, Clone)]
struct NameParts {
    start: usize,
    end: usize,
    root: bool,
    parents: usize,
    segs: Vec<String>,
    is_null: bool,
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

fn is_name_start(x: u8) -> bool {
    is_name_lead(x) || x == 0x5C || x == 0x5E || x == 0x2E || x == 0x2F
}

fn parse_name_parts(b: &[u8], off: usize) -> Option<NameParts> {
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

fn split_name_str(name: &str) -> (bool, Vec<String>) {
    let (abs, rest) = match name.strip_prefix('\\') {
        Some(r) => (true, r),
        None => (false, name),
    };
    let segs: Vec<String> = rest
        .split('.')
        .filter(|s| !s.is_empty())
        .map(String::from)
        .collect();
    (abs, segs)
}

fn is_container_kind(kind: &str) -> bool {
    matches!(kind, "Scope" | "Device" | "Processor" | "PowerRes" | "ThermalZone")
}

/// Raw-container scope chain fallback. Existing strict/tail container
/// discovery can drop a whole Device when the DSDT degrades; the raw
/// scan still carries the enclosing Scope/Device pair (VDOF on Y9000K:
/// `\_SB.PC00` -> VMD0 -> VDOF). Only used when chain_for is empty.
fn raw_scope_chain_for(t: &TableScan, off: usize) -> Vec<Container> {
    let mut cands: Vec<&Container> = t
        .raw_objs
        .iter()
        .filter(|c| is_container_kind(c.kind) && c.start <= off && off < c.end && c.start <= c.end)
        .collect();
    if cands.is_empty() {
        return Vec::new();
    }
    // Innermost first: largest start, then smallest span.
    cands.sort_by(|a, b| {
        b.start
            .cmp(&a.start)
            .then_with(|| (a.end - a.start).cmp(&(b.end - b.start)))
    });
    let mut chain: Vec<Container> = Vec::new();
    let mut cur: &Container = cands[0];
    for _ in 0..MAX_PATH_SEGS {
        chain.push(cur.clone());
        let mut best: Option<&Container> = None;
        for c in t.raw_objs.iter() {
            if !is_container_kind(c.kind) {
                continue;
            }
            // Properly enclosing span (strictly larger and containing it).
            let encloses = c.start <= cur.start && cur.end <= c.end
                && (c.start < cur.start || c.end > cur.end);
            if !encloses {
                continue;
            }
            if best
                .map(|b| (c.end - c.start) < (b.end - b.start))
                .unwrap_or(true)
            {
                best = Some(c);
            }
        }
        match best {
            Some(p) => cur = p,
            None => break,
        }
    }
    chain
}

fn method_container_segs(t: &TableScan, m: &Method) -> Vec<String> {
    let chain = t.chain_for(m.op_off);
    let mut segs = TableScan::chain_segs(&chain);
    if segs.is_empty() {
        let raw = raw_scope_chain_for(t, m.op_off);
        segs = TableScan::chain_segs(&raw);
    }
    segs
}

#[derive(Debug, Clone)]
struct NsEntry {
    path: Vec<String>,
    argc: u8,
}

/// Full MethodOp scan for call-site resolution. `TableScan::methods`
/// keeps the classifier's historical 1024-method cap; a large DSDT has
/// more MethodOp-shaped sites than that (Y9000K: VDOF is after the cap),
/// so the call walker uses its own capped scan.
fn scan_all_methods(b: &[u8]) -> Result<Vec<Method>, &'static str> {
    let mut out: Vec<Method> = Vec::new();
    for off in 36..b.len().saturating_sub(6) {
        if b[off] != 0x14 {
            continue;
        }
        let Some((length, p)) = super::pkg_length(b, off + 1) else { continue };
        if length == 0 || off + 1 + length > b.len() {
            continue;
        }
        let stop = off + 1 + length;
        let Some((name, nlen)) = super::parse_name(b, p) else { continue };
        if name.is_empty() || p + nlen >= stop {
            continue;
        }
        if out.len() >= MAX_ALL_METHODS {
            return Err("method scan cap");
        }
        out.push(Method {
            name,
            op_off: off,
            body_start: p + nlen + 1,
            body_end: stop,
            flags: b[p + nlen],
        });
    }
    Ok(out)
}

/// Full-path External declarations in this table that are NOT MethodObj
/// (data/field/device objects). A raw MethodOp false-positive can collide
/// with such an object's name (Y9000K: `RD3C` is an IntObj External but a
/// byte pattern inside a buffer looks like Method(RD3C)); those shadowed
/// names must not enter the call namespace or the explicit call graph.
fn nonmethod_external_paths(b: &[u8]) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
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
            if !out.contains(&nr.segs) {
                out.push(nr.segs);
            }
        }
        off = nr.end + 2;
    }
    out
}

fn is_shadowed(path: &[String], shadow: &[Vec<String>]) -> bool {
    shadow.iter().any(|p| p == path)
}

fn build_namespace(t: &TableScan, methods: &[Method]) -> Result<Vec<NsEntry>, &'static str> {
    let mut ns: Vec<NsEntry> = Vec::new();
    let shadow = nonmethod_external_paths(&t.buf);
    for m in methods {
        let (abs, msegs) = split_name_str(&m.name);
        if msegs.is_empty() {
            continue;
        }
        let mut path: Vec<String> = if abs {
            Vec::new()
        } else {
            method_container_segs(t, m)
        };
        if path.len() + msegs.len() > MAX_PATH_SEGS {
            continue;
        }
        path.extend(msegs);
        if is_shadowed(&path, &shadow) {
            continue;
        }
        if ns.len() >= MAX_NS_ENTRIES {
            return Err("namespace cap");
        }
        ns.push(NsEntry {
            path,
            argc: m.flags & 0x07,
        });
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
            if !is_shadowed(&nr.segs, &shadow) {
                if ns.len() >= MAX_NS_ENTRIES {
                    return Err("namespace cap");
                }
                ns.push(NsEntry {
                    path: nr.segs,
                    argc,
                });
            }
            off = nr.end + 2;
        } else {
            off = nr.end + 2;
        }
    }
    Ok(ns)
}

fn lookup_exact(
    ns: &[NsEntry],
    path: &[String],
) -> Result<Option<(Vec<String>, u8)>, &'static str> {
    let mut found: Option<(Vec<String>, u8)> = None;
    for e in ns {
        if e.path.len() == path.len() && e.path.iter().zip(path.iter()).all(|(a, b)| a == b) {
            match &found {
                None => found = Some((e.path.clone(), e.argc)),
                Some((_, a)) if *a == e.argc => {}
                Some(_) => return Err("conflicting method arity"),
            }
        }
    }
    Ok(found)
}

fn resolve_method(
    ns: &[NsEntry],
    nr: &NameParts,
    scope: &[String],
) -> Result<Option<(Vec<String>, u8)>, &'static str> {
    if nr.is_null || nr.segs.is_empty() {
        return Ok(None);
    }
    if nr.root {
        return lookup_exact(ns, &nr.segs);
    }
    if nr.parents > 0 {
        if nr.parents > scope.len() {
            return Err("parent prefix above root");
        }
        let mut path: Vec<String> = scope[..scope.len() - nr.parents].to_vec();
        path.extend(nr.segs.iter().cloned());
        return lookup_exact(ns, &path);
    }
    // Relative NameString: current scope first, then ancestors.
    for k in 0..=scope.len() {
        let mut path: Vec<String> = scope[..scope.len() - k].to_vec();
        path.extend(nr.segs.iter().cloned());
        if let Some(a) = lookup_exact(ns, &path)? {
            return Ok(Some(a));
        }
    }
    Ok(None)
}

struct Walker<'a> {
    buf: &'a [u8],
    ns: &'a [NsEntry],
    scope: Vec<String>,
    calls: Vec<CallSite>,
    /// Every resolved method invocation edge, including expression/arg
    /// calls (used for explicit `_EJ*` reachability in arm_seg auto).
    edges: Vec<Vec<String>>,
    pos: usize,
}

impl<'a> Walker<'a> {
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
        let resolved = resolve_method(self.ns, &nr, &self.scope)?;
        match resolved {
            Some((resolved_path, n)) => {
                if n > 7 {
                    return Err("bad method arity");
                }
                if self.edges.len() >= MAX_CALL_SITES {
                    return Err("call graph edge cap");
                }
                self.edges.push(resolved_path.clone());
                for _ in 0..n {
                    self.parse_expr(stop, depth + 1)?;
                }
                if statement && n == 0 {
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
                // Named data / field / local reference: zero arguments.
                Ok(())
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
        self.parse_expr(pstop, depth + 1)?;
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
        self.parse_expr(pstop, depth + 1)?;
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
            self.parse_expr(pstop, depth + 1)?;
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
            0x0C => self.skip(5, stop),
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
                self.parse_name_advance(stop).map(|_| ())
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
                self.parse_name_advance(stop).map(|_| ())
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
                        self.parse_name_advance(stop).map(|_| ())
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
                        self.parse_name_advance(stop)?;
                        self.skip(1, stop)
                    }
                    // Event(NameString)
                    0x02 => {
                        self.skip(2, stop)?;
                        self.parse_name_advance(stop).map(|_| ())
                    }
                    // OpRegion(NameString, RegionSpace, RegionOffset, RegionLen)
                    0x80 => {
                        self.skip(2, stop)?;
                        self.parse_name_advance(stop)?;
                        self.skip(1, stop)?;
                        self.parse_expr(stop, depth + 1)?;
                        self.parse_expr(stop, depth + 1)
                    }
                    // Field / IndexField / BankField: opaque PkgLength
                    0x81 | 0x86 | 0x87 => {
                        let at = self.pos + 2;
                        self.skip_pkg(at, stop)
                    }
                    // Device / Processor / PowerRes / ThermalZone: opaque PkgLength
                    0x82 | 0x83 | 0x84 | 0x85 => {
                        let at = self.pos + 2;
                        self.skip_pkg(at, stop)
                    }
                    // DataRegion(NameString, TermArg, TermArg, TermArg)
                    0x88 => {
                        self.skip(2, stop)?;
                        self.parse_name_advance(stop)?;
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
                self.parse_name_advance(stop)?;
                self.parse_name_advance(stop).map(|_| ())
            }
            0x08 => {
                self.pos += 1;
                self.parse_name_advance(stop)?;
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
    let (abs, msegs) = split_name_str(&m.name);
    if msegs.is_empty() {
        return Err("empty method name");
    }
    let mut path: Vec<String> = if abs {
        Vec::new()
    } else {
        method_container_segs(t, m)
    };
    if path.len() + msegs.len() > MAX_PATH_SEGS {
        return Err("method path cap");
    }
    path.extend(msegs);
    Ok(path)
}

fn scan_method_calls(
    t: &TableScan,
    ns: &[NsEntry],
    m: &Method,
) -> Result<MethodCallScan, &'static str> {
    let mut scope = if m.name.starts_with('\\') {
        Vec::new()
    } else {
        method_container_segs(t, m)
    };
    let (abs, msegs) = split_name_str(&m.name);
    if abs {
        scope.clear();
    }
    if scope.len() + msegs.len() > MAX_PATH_SEGS {
        return Err("method path cap");
    }
    scope.extend(msegs);
    if m.body_start > m.body_end || m.body_end > t.buf.len() {
        return Err("bad method body window");
    }
    let mut w = Walker {
        buf: &t.buf,
        ns,
        scope,
        calls: Vec::new(),
        edges: Vec::new(),
        pos: m.body_start,
    };
    w.parse_term_list(m.body_end, 0)?;
    if w.pos != m.body_end {
        return Err("method body leftover");
    }
    Ok(MethodCallScan {
        calls: w.calls,
        edges: w.edges,
    })
}

fn calls_in_method(
    t: &TableScan,
    ns: &[NsEntry],
    m: &Method,
) -> Result<Vec<CallSite>, &'static str> {
    Ok(scan_method_calls(t, ns, m)?.calls)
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
        let mut callers: Vec<&Method> = Vec::new();
        for m in &methods {
            if m.name != caller {
                continue;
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
        let ns = build_namespace(self, &methods)?;
        calls_in_method(self, &ns, chosen_caller)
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
            .map_err(|_| ScanError::Ambiguous)?;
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
                .get(n.checked_sub(1).ok_or(ScanError::Ambiguous)?)
                .cloned()
                .ok_or(ScanError::Ambiguous)?,
            None => {
                if matched.len() != 1 {
                    return Err(ScanError::Ambiguous);
                }
                matched[0].clone()
            }
        };
        Ok(site)
    }

    /// Canonical method path for a MethodOp offset (same namespace path
    /// model as call resolution; raw-container fallback included).
    pub fn method_path_at(&self, op_off: usize) -> Result<Vec<String>, String> {
        let methods = scan_all_methods(&self.buf).map_err(String::from)?;
        let m = methods
            .iter()
            .find(|m| m.op_off == op_off)
            .ok_or_else(|| format!("method op @{op_off:#x} not found"))?;
        method_full_path(self, m).map_err(String::from)
    }

    /// All unique canonical method paths defined in this table (raw
    /// MethodOp scan; malformed/false-positive entries whose path cannot
    /// be resolved are skipped).
    pub fn all_method_paths(&self) -> Result<Vec<Vec<String>>, String> {
        let methods = scan_all_methods(&self.buf).map_err(String::from)?;
        let shadow = nonmethod_external_paths(&self.buf);
        let mut out: Vec<Vec<String>> = Vec::new();
        for m in &methods {
            if let Ok(p) = method_full_path(self, m) {
                if is_shadowed(&p, &shadow) {
                    continue;
                }
                if !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        Ok(out)
    }

    /// Parse one method's full call graph (calls + all invocation edges)
    /// by canonical path. `Ok(None)` when this table does not define it;
    /// ambiguity/malformed body is a fail-closed error.
    pub fn method_call_scan_by_path(
        &self,
        path: &[String],
    ) -> Result<Option<MethodCallScan>, String> {
        let methods = scan_all_methods(&self.buf).map_err(String::from)?;
        let shadow = nonmethod_external_paths(&self.buf);
        let mut matches: Vec<&Method> = Vec::new();
        for m in &methods {
            match method_full_path(self, m) {
                Ok(p) if p == path && !is_shadowed(&p, &shadow) => matches.push(m),
                _ => {}
            }
        }
        if matches.is_empty() {
            return Ok(None);
        }
        if matches.len() > 1 {
            return Err(format!("ambiguous method definition for {}", path.join(".")));
        }
        let ns = build_namespace(self, &methods).map_err(String::from)?;
        scan_method_calls(self, &ns, matches[0])
            .map(Some)
            .map_err(|e| {
                format!(
                    "call scan failed for {}@{:#x}: {e}",
                    path.join("."),
                    matches[0].op_off
                )
            })
    }

    /// Find all standalone zero-arg call sites in this table resolving to
    /// `target_path`. Only methods whose raw body contains the target's
    /// final NameSeg are parsed (candidate filter); any parse error in a
    /// candidate method is returned as a fail-closed error so arm_seg
    /// cannot miss an ambient edge silently.
    pub fn call_sites_to_path(
        &self,
        target_path: &[String],
    ) -> Result<Vec<MethodCallSite>, String> {
        let last = target_path
            .last()
            .ok_or_else(|| String::from("empty target path"))?;
        let lb = last.as_bytes();
        if lb.len() != 4 {
            return Err(format!("target {last} is not a 4-char NameSeg"));
        }
        let needle: [u8; 4] = [lb[0], lb[1], lb[2], lb[3]];
        let methods = scan_all_methods(&self.buf).map_err(String::from)?;
        let shadow = nonmethod_external_paths(&self.buf);
        let ns = build_namespace(self, &methods).map_err(String::from)?;
        let mut out: Vec<MethodCallSite> = Vec::new();
        for m in &methods {
            if !self.body_has_name(m.body_start, m.body_end, &needle) {
                continue;
            }
            let caller_path =
                method_full_path(self, m).map_err(|e| format!("caller {}: {e}", m.name))?;
            if is_shadowed(&caller_path, &shadow) {
                continue;
            }
            let scan = scan_method_calls(self, &ns, m).map_err(|e| {
                format!(
                    "caller {} ({}) parse failed: {e}",
                    m.name,
                    caller_path.join(".")
                )
            })?;
            let caller_name = caller_path.last().cloned().unwrap_or_default();
            for call in scan.calls {
                if call.resolved_path == target_path {
                    out.push(MethodCallSite {
                        caller_path: caller_path.clone(),
                        caller_name: caller_name.clone(),
                        call,
                    });
                }
            }
        }
        Ok(out)
    }
}
