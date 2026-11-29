//! Composite gadget walk — closes the census's lcall truncation blind spot.
//!
//! The census scan terminates each candidate path at the first control
//! transfer (lcall included), so "pop operands -> lcall(write leaf) -> leaf
//! rets into the next frame" composites are invisible. This module re-walks
//! every byte offset with the interpreter's exact call ABI (interp.rs):
//!
//! - `lcall`/`call`: push(next) — sp -= 4, control enters the callee
//! - `ret`/`iret`: pc = pop — sp += 4; at depth 0 that popped word is the
//!   NEXT frame slot (composite ends), at depth > 0 it is the pushed return
//!   address (walk resumes in the caller)
//! - `mpop $rN` [+ imm]: sp += (N+1)*4 [+ imm]; `mpopret`/`mpopaddret`
//!   additionally read the next word as pc (+4): at depth 0 that read is the
//!   next frame slot (composite ends), at depth > 0 the pushed return
//! - `mpush $rN`: sp -= (N+1)*4
//!
//! A composite result records the net frame cost (sp advance from the entry
//! frame slot to the next frame slot read), whether a register-indirect I/O
//! write happened on the composed path, and every `D[$sp..]` operand offset
//! (the frame feed points). Calibration contract: the stock TU102 write
//! gadget 0x10b9 must come out at cost 0x18 with a stack operand — the
//! stride the frame grammar is built on.

use crate::decode::decode_one;
use crate::isa::Variant;
use std::collections::BTreeSet;

pub struct Composite {
    pub entry_va: u64,
    pub end: &'static str,
    /// net sp advance from the entry frame slot to the next frame slot read
    pub cost: i64,
    pub io_forms: Vec<String>,
    /// `D[$sp..]` operand offsets relative to sp AT GADGET ENTRY
    pub sp_ops: Vec<i64>,
    pub steps: usize,
    pub path: String,
}

struct Walk {
    pc: u64,
    sp: i64,
    call_stack: Vec<u64>,
    io_forms: Vec<String>,
    sp_ops: Vec<i64>,
    insns: Vec<String>,
    steps: usize,
}

/// Walk one entry. `base` = VA of buf[0]. Budgeted, loop-guarded,
/// path-sensitive (conditional branches and `exit` are dead ends; an
/// unconditional `bra` is followed).
pub fn walk_composite(
    buf: &[u8],
    base: u64,
    var: Variant,
    entry_va: u64,
    max_depth: usize,
    max_steps: usize,
) -> Option<Composite> {
    let mut w = Walk {
        pc: entry_va,
        sp: 4, // the entry frame slot has been consumed (pc was read from it)
        call_stack: Vec::new(),
        io_forms: Vec::new(),
        sp_ops: Vec::new(),
        insns: Vec::new(),
        steps: 0,
    };
    let mut visited = BTreeSet::new();
    loop {
        if w.steps >= max_steps || w.insns.len() >= 160 {
            return Some(finish(entry_va, w, "budget"));
        }
        let key = ((w.pc as i64) << 8) | (w.call_stack.len() as i64).min(0xff);
        if !visited.insert(key) {
            return Some(finish(entry_va, w, "loop"));
        }
        let off = (w.pc - base) as usize;
        if off >= buf.len() {
            return Some(finish(entry_va, w, "eof"));
        }
        let insn = decode_one(buf, off, base, var);
        w.steps += 1;
        if insn.is_unknown() {
            w.pc += (insn.oplen.max(1)) as u64;
            continue;
        }
        let rendered = insn.render();
        let next = w.pc + insn.oplen as u64;
        // stack-relative operand feeds (the frame-feed candidates)
        if rendered.contains("D[$sp") {
            if let Some(k) = rendered.split("$sp").nth(1).and_then(|rest| {
                let (sign, rest) = match rest.trim_start().strip_prefix('-') {
                    Some(r) => (-1i64, r),
                    None => (1i64, rest.trim_start().strip_prefix('+').unwrap_or(rest.trim_start())),
                };
                let hex = rest
                    .trim_start_matches(']')
                    .split(|c: char| !c.is_ascii_hexdigit())
                    .next()
                    .unwrap_or("")
                    .trim_start_matches("0x");
                if hex.is_empty() {
                    None
                } else {
                    Some(sign * i64::from_str_radix(hex, 16).unwrap_or(0))
                }
            }) {
                w.sp_ops.push(k - w.sp); // relative to sp AT GADGET ENTRY
            }
        }
        let depth = w.call_stack.len();
        match insn.name.as_str() {
            "lcall" | "call" => {
                if depth >= max_depth {
                    return Some(finish(entry_va, w, "depth"));
                }
                if let Some((_, tgt)) = insn.targets().first() {
                    w.call_stack.push(next);
                    w.sp -= 4;
                    w.pc = *tgt as u64;
                } else {
                    return Some(finish(entry_va, w, "nocalltgt"));
                }
            }
            "ret" | "iret" => {
                w.sp += 4;
                if depth == 0 {
                    return Some(finish(entry_va, w, "ret-frame"));
                }
                let ret_va = w.call_stack.pop().unwrap();
                w.pc = ret_va;
            }
            "mpop" | "mpopret" | "mpopadd" | "mpopaddret" => {
                let n = regs_in(&insn);
                w.sp += (n as i64) * 4;
                if let Some(imm) = insn.imms().into_iter().find(|v| *v > 0 && *v < 0x1000) {
                    // the epilogue's canary-slot release (interp: sp += imm)
                    w.sp += imm;
                }
                if insn.name != "mpop" && insn.name != "mpopadd" {
                    w.sp += 4; // pc = [sp]
                    if depth == 0 {
                        return Some(finish(entry_va, w, "ret-frame"));
                    }
                    let ret_va = w.call_stack.pop().unwrap();
                    w.pc = ret_va;
                }
            }
            "mpush" => {
                let n = regs_in(&insn);
                w.sp -= (n as i64) * 4;
            }
            "push" => w.sp -= 4,
            "pop" => w.sp += 4,
            "exit" => return Some(finish(entry_va, w, "exit")),
            "lbra" => return Some(finish(entry_va, w, "lbra")),
            "bra" => {
                // follow only the unconditional absolute form; conditional
                // and register forms are path-sensitive dead ends
                let has_target = insn.targets().first().is_some();
                let unconditional =
                    has_target && !rendered.contains("$r") && !rendered.contains(" e ") && !rendered.contains(" ne ");
                if unconditional {
                    if let Some((_, tgt)) = insn.targets().first() {
                        w.pc = *tgt as u64;
                    } else {
                        return Some(finish(entry_va, w, "bra"));
                    }
                } else {
                    return Some(finish(entry_va, w, "bra-cond"));
                }
            }
            _ => {
                if insn.name == "iowr" || insn.name == "iowrs" {
                    w.io_forms.push(rendered.clone());
                }
            }
        }
        if insn.endmark() {
            return Some(finish(entry_va, w, "endmark"));
        }
        w.insns.push(rendered);
        w.pc = next.max(w.pc + 1);
    }
}

/// register count for mpush/mpop family (the $rN operand names the top)
fn regs_in(insn: &crate::decode::Insn) -> usize {
    insn.render()
        .split_whitespace()
        .find_map(|t| t.trim_end_matches(',').strip_prefix("$r"))
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(0)
        + 1
}

fn finish(entry_va: u64, w: Walk, end: &'static str) -> Composite {
    Composite {
        entry_va: entry_va,
        end,
        cost: w.sp,
        io_forms: w.io_forms,
        sp_ops: w.sp_ops,
        steps: w.steps,
        path: w.insns.join(" | "),
    }
}
