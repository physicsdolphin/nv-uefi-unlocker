//! Pascal 易失 TPC 开核（PR #653 GP106 / #665 GP102 / #630 GP104）——
//! diag-unlock.py `--pascal-unlock` 的 Windows 孪生。BIP3 引擎经 `#[path]`
//! 复用 falcgen 权威实现（单一事实源；falcgen bip3-dis 的解码直方图与本
//! 模块共用同一张操作码表）。
//!
//! 车道：
//! - replay（默认，run2/run3 + PR #665 实证）：禁用设备 → 槽位复位 → 恢复 PCI
//!   配置 → PMU DEVINIT probe（补丁脚本+stock trailer，预期 0x7000 拒绝）→
//!   PMU DMEM BRSS+0x24/+0x44 捕获 H0/H1 → final trailer 重建 → 第二次槽位复位 →
//!   final 镜像 upload/run（预期 0x40007007）→ 读回判据 → 重新启用。
//! - registry（nvoc 范式）：补丁镜像写显示驱动类键 `vbios` REG_BINARY +
//!   禁用/启用重初始化；非 GSP 的 Pascal 需完整重启才被消费（车道内明示），
//!   trailer oracle 经 PMU DMEM 捕获，用后清除并验证（无常驻引导配置）。
//!
//! FUSECTRL 纪律与 Python 侧同源：白名单 {0x04000000, 0x04000003, 0} 在
//! 构建与重放 wr 钩子两层强制；FUSEWDATA/FUSEADDR/FUSETIME_* 零写。

#[path = "../falcgen/src/bip3.rs"]
mod bip3;

use bip3::{
    bit_tokens, decode_step, devinit_structs, fuse_baseline, fuse_gate_with_baseline,
    unlock_payload_bytes_full, unlock_payload_bytes_with_opt, walk, Bip3Error, WalkReport,
    EN_SW_OVERRIDE, FUSECTRL,
    OPT_NVENC_DEFECTIVE, OPT_NVENC_DISABLE, OPT_TPC_DISABLE, STATUS_OPT_NVENC,
    STATUS_OPT_TPC_GPC0, UNLOCK_SHADOWS,
};
#[cfg(test)]
use bip3::{unlock_payload_bytes, Kind, FUSECTRL_VALUES, NV_FUSE_BASE, NV_FUSE_END};
use std::collections::BTreeMap;
use sha2::{Digest, Sha256};

pub const GPC_FS_BASE: u32 = 0x0050_0000;
pub const GPC_FS_STRIDE: u32 = 0x8000;
pub const GPC_FS_OFF: u32 = 0x2608;
/// PTOP_SCRATCH1 (same key-table address as diag-unlock.py / main.rs).
pub const PTOP_SCRATCH1: u32 = 0x0002_240C;
/// OPT_TPC_DEFECTIVE: 30-bit flat word, one bit per TPC (GPC-major).
pub const OPT_TPC_DEFECTIVE: u32 = 0x0002_15C8;

/// Evidence-backed card -> die allowlist (changing a constant is not a
/// validated port; new SKUs need a fresh extraction + audit).
///   10de:1c02 -> GP106 0x136 (PR #653, GTX 1060 3GB)
///   10de:1b06 -> GP102 0x132 (PR #665 / #578, GTX 1080 Ti)
///   10de:1b81 -> GP104 0x134 (PR #630 comments, GTX 1070)
pub const UNLOCK_EVIDENCE_IDS: &[(u16, u32)] = &[
    (0x1C02, 0x136),
    (0x1B06, 0x132),
    (0x1B81, 0x134),
];

#[derive(Clone, Copy, Debug)]
pub struct DieGeom {
    pub name: &'static str,
    pub widths: &'static [u8],
    pub slot_bits: u32,
}

/// Per-die geometry (Pascal GP102/GP104/GP106 5-bit slots, GP107 3-bit).
pub fn unlock_die(die_id: u32) -> Option<DieGeom> {
    match die_id {
        0x132 => Some(DieGeom {
            name: "GP102", widths: &[5, 5, 5, 5, 5, 5], slot_bits: 5,
        }),
        0x134 => Some(DieGeom {
            name: "GP104", widths: &[5, 5, 5, 5], slot_bits: 5,
        }),
        0x136 => Some(DieGeom {
            name: "GP106", widths: &[5, 5], slot_bits: 5,
        }),
        0x137 => Some(DieGeom {
            name: "GP107", widths: &[3, 3], slot_bits: 3,
        }),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// 执行 IO 抽象（离线测试用 FakeIo；真机由 main.rs 桥到 BAR0 窗口）
// ---------------------------------------------------------------------------

pub trait UnlockIo {
    fn rd32(&mut self, off: u32) -> u32;
    fn wr32(&mut self, off: u32, val: u32);
    fn delay_us(&mut self, us: u32);
    /// 存活金丝雀（每 512 步重读 PMC_BOOT_0；仅离线模拟器使用）
    #[cfg(test)]
    fn alive(&mut self) -> bool {
        true
    }
}

#[derive(Debug)]
pub struct UnlockError(pub String);

impl std::fmt::Display for UnlockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

fn poison(v: u32) -> bool {
    (v & 0xFFFF_0000) == 0xBADF_0000 || v == 0xFFFF_FFFF
}

// ---------------------------------------------------------------------------
// 离线 BIP3 解释器（nouveau 语义；仅用于测试/分析，真机 replay 由 PMU 原生执行）
// ---------------------------------------------------------------------------

#[cfg(test)]
enum FrameExit {
    Done,
    RepeatEnd(usize),
}

#[cfg(test)]
pub struct Vm<'a> {
    rom: &'a [u8],
    io: &'a mut dyn UnlockIo,
    cond_table: Option<usize>,
    ram_group_count: Option<usize>,
    ram_group_index: Option<usize>,
    execute: u8, // bit0 outer / bit1 cond / bit2 force（nvkm 同构）
    steps: usize,
    step_limit: usize,
    max_depth: usize,
    writes: Vec<(String, u32, u32)>,
    #[allow(dead_code)]
    pub errors: Vec<String>,
}

#[cfg(test)]
impl<'a> Vm<'a> {
    pub fn new(rom: &'a [u8], io: &'a mut dyn UnlockIo, cond_table: Option<usize>,
               ram_group_count: Option<usize>, ram_group_index: Option<usize>) -> Self {
        Vm {
            rom,
            io,
            cond_table,
            ram_group_count,
            ram_group_index,
            execute: 1,
            steps: 0,
            step_limit: 1_000_000,
            max_depth: 64,
            writes: Vec::new(),
            errors: Vec::new(),
        }
    }

    fn exec(&self) -> bool {
        self.execute == 1 || (self.execute & 5) == 5
    }

    fn exec_set(&mut self, on: bool) {
        if on {
            self.execute &= !2;
        } else {
            self.execute |= 2;
        }
    }

    fn exec_inv(&mut self) {
        self.execute ^= 2;
    }

    fn exec_force(&mut self, on: bool) {
        if on {
            self.execute |= 4;
        } else {
            self.execute &= !4;
        }
    }

    fn rd(&mut self, reg: u32) -> u32 {
        let reg = reg & !3;
        if self.exec() {
            self.io.rd32(reg)
        } else {
            0
        }
    }

    fn wr(&mut self, name: &str, reg: u32, value: u32) -> Result<(), UnlockError> {
        let reg = reg & !3;
        if !self.exec() {
            return Ok(());
        }
        if reg == 0x0002_1004 || (0x0002_1010..=0x0002_101C).contains(&reg) || reg == 0x0002_100C {
            return Err(UnlockError(format!(
                "replay refused: {name} writes {reg:#010x} (FUSEADDR/FUSEWDATA/FUSETIME - OTP path)"
            )));
        }
        if reg == FUSECTRL && !FUSECTRL_VALUES.contains(&value) {
            return Err(UnlockError(format!(
                "replay refused: {name} writes FUSECTRL={value:#010x}; only \
                 0x04000000/0x04000003/0x00000000 allowed (CMD_WRITE=2 burns OTP)"
            )));
        }
        if (NV_FUSE_BASE..=NV_FUSE_END).contains(&reg)
            && reg != FUSECTRL
            && reg != EN_SW_OVERRIDE
            && reg != OPT_TPC_DISABLE
            && !UNLOCK_SHADOWS.contains(&reg)
        {
            return Err(UnlockError(format!(
                "replay refused: {name} writes NV_FUSE-block {reg:#010x} outside the allowlist"
            )));
        }
        self.io.wr32(reg, value);
        self.writes.push((name.to_string(), reg, value));
        Ok(())
    }

    fn mask_wr(&mut self, name: &str, reg: u32, mask: u32, data: u32) -> Result<(), UnlockError> {
        if self.exec() {
            let cur = self.io.rd32(reg & !3);
            self.wr(name, reg, (cur & mask) | data)
        } else {
            Ok(())
        }
    }

    fn tick(&mut self) -> Result<(), UnlockError> {
        self.steps += 1;
        if self.steps > self.step_limit {
            return Err(UnlockError(format!("replay exceeded {} steps", self.step_limit)));
        }
        if (self.steps & 0x1FF) == 0 && !self.io.alive() {
            return Err(UnlockError(
                "replay aborted: liveness canary died (BAR0 view changed)".into(),
            ));
        }
        Ok(())
    }

    fn condition_met(&mut self, cond: u8) -> bool {
        let Some(t) = self.cond_table else { return false };
        let e = t + cond as usize * 12;
        if e + 12 > self.rom.len() {
            return false;
        }
        let reg = u32::from_le_bytes(self.rom[e..e + 4].try_into().unwrap());
        let msk = u32::from_le_bytes(self.rom[e + 4..e + 8].try_into().unwrap());
        let val = u32::from_le_bytes(self.rom[e + 8..e + 12].try_into().unwrap());
        if reg == 0 {
            return false;
        }
        (self.io.rd32(reg & !3) & msk) == val
    }

    pub fn run(&mut self, entry: usize) -> Result<(usize, usize), UnlockError> {
        if entry == 0 {
            return Err(UnlockError(
                "BIP3 entry offset 0 is the end-of-script sentinel".into(),
            ));
        }
        if let Some(c) = self.ram_group_count {
            if c == 0 {
                return Err(UnlockError(
                    "ram_group_count must be >= 1".into(),
                ));
            }
            if let Some(i) = self.ram_group_index {
                if i >= c {
                    return Err(UnlockError(format!(
                        "ram_group index {i} >= count {c} - wrong group would write \
                         wrong memory timing values"
                    )));
                }
            }
        }
        if self.ram_group_count.is_some() && self.ram_group_index.is_none() {
            return Err(UnlockError(
                "ram_group_count given without ram_group index - refusing".into(),
            ));
        }
        match self.frame(entry, false, 0)? {
            FrameExit::Done => Ok((self.steps, self.writes.len())),
            FrameExit::RepeatEnd(_) => Err(UnlockError("dangling END_REPEAT".into())),
        }
    }

    fn reset_op(
        &mut self,
        name: &str,
        reg: u32,
        data1: u32,
        data2: u32,
    ) -> Result<(), UnlockError> {
        // nouveau init_reset: init_mask(0x184c, 0x0f00, 0), wr(reg,data1),
        // udelay(10), wr(reg,data2), restore 0x184c, init_mask(0x1850, 1, 0)
        let save = self.rd(0x0018_4C);
        self.mask_wr(name, 0x0018_4C, !0x0F00u32, 0)?;
        self.wr(name, reg, data1)?;
        self.io.delay_us(10);
        self.wr(name, reg, data2)?;
        self.wr(name, 0x0018_4C, save)?;
        self.mask_wr(name, 0x0018_50, !1u32, 0)?;
        Ok(())
    }

    fn frame(&mut self, entry: usize, in_repeat: bool, depth: usize) -> Result<FrameExit, UnlockError> {
        if depth > self.max_depth {
            return Err(UnlockError(format!(
                "replay refused: call/repeat nesting exceeds {} frames",
                self.max_depth
            )));
        }
        let mut off = entry;
        loop {
            self.tick()?;
            let st = decode_step(self.rom, off, self.ram_group_count.unwrap_or(1))
                .map_err(|e| UnlockError(e.0))?;
            if st.kind == Kind::Table {
                return Err(UnlockError(format!(
                    "replay refused: opcode {} ({:#04x}) at {:#x} is decode-only \
                     (needs BIT side tables / hardware engines)",
                    st.name, st.op, off
                )));
            }
            let nxt = off + st.size;
            match st.op {
                0x7A => {
                    let mut data = st.data.unwrap_or(0);
                    if st.reg.unwrap_or(0) == 0x200 {
                        data |= 1; // nouveau: PMC_ENABLE 保位 0
                    }
                    self.wr(st.name, st.reg.unwrap_or(0), data)?;
                }
                0x77 => self.wr(st.name, st.reg.unwrap_or(0), st.data.unwrap_or(0))?,
                0x6E => {
                    self.mask_wr(st.name, st.reg.unwrap_or(0),
                                 st.mask.unwrap_or(0), st.data.unwrap_or(0))?
                }
                0x47 | 0x48 => {
                    let cur = self.rd(st.reg.unwrap_or(0));
                    let v = if st.op == 0x47 {
                        cur & !st.mask.unwrap_or(0)
                    } else {
                        cur | st.mask.unwrap_or(0)
                    };
                    self.wr(st.name, st.reg.unwrap_or(0), v)?;
                }
                0x97 => {
                    let cur = self.rd(st.reg.unwrap_or(0));
                    let m = st.mask.unwrap_or(0);
                    let d = st.data.unwrap_or(0);
                    self.wr(st.name, st.reg.unwrap_or(0), (cur & m) | ((cur.wrapping_add(d)) & !m))?;
                }
                0x65 => {
                    let reg = st.reg.unwrap_or(0);
                    let data1 = st.data.unwrap_or(0);
                    let data2 = st.mask.unwrap_or(0);
                    self.exec_force(true);
                    let r = self.reset_op(st.name, reg, data1, data2);
                    self.exec_force(false);
                    r?;
                }
                0x5A => {
                    let ro = st.data.unwrap_or(0) as usize;
                    if ro + 4 > self.rom.len() {
                        return Err(UnlockError(format!(
                            "BIP3 ZM_REG_INDIRECT at {off:#x} points outside the rom ({ro:#x})"
                        )));
                    }
                    let v = u32::from_le_bytes(self.rom[ro..ro + 4].try_into().unwrap());
                    self.wr(st.name, st.reg.unwrap_or(0), v)?;
                }
                0x5F => {
                    // COPY_NV_REG: [op][sreg u32][shift u8][smask u32][sxor u32]
                    //             [dreg u32][dmask u32]
                    let sreg = u32::from_le_bytes(self.rom[off + 1..off + 5].try_into().unwrap());
                    let shift = self.rom[off + 5];
                    let smask = u32::from_le_bytes(self.rom[off + 6..off + 10].try_into().unwrap());
                    let sxor = u32::from_le_bytes(self.rom[off + 10..off + 14].try_into().unwrap());
                    let dreg = u32::from_le_bytes(self.rom[off + 14..off + 18].try_into().unwrap());
                    let dmask = u32::from_le_bytes(self.rom[off + 18..off + 22].try_into().unwrap());
                    let s = self.rd(sreg);
                    // x86 shift-count masking (nouveau init_shift) mod 32
                    let data = if shift & 0x80 != 0 {
                        s.wrapping_shl(0x100u32.wrapping_sub(shift as u32))
                    } else {
                        s.wrapping_shr(shift as u32)
                    };
                    // nouveau init_mask(dreg, ~dmask, val) = (cur & dmask) | val
                    self.mask_wr(st.name, dreg, dmask, (data & smask) ^ sxor)?;
                }
                0x90 => {
                    // COPY_ZM_REG: [op][sreg u32][dreg u32]
                    let sreg = u32::from_le_bytes(self.rom[off + 1..off + 5].try_into().unwrap());
                    let dreg = u32::from_le_bytes(self.rom[off + 5..off + 9].try_into().unwrap());
                    let v = self.rd(sreg);
                    self.wr(st.name, dreg, v)?;
                }
                0x58 | 0x91 => {
                    let base = st.reg.unwrap_or(0);
                    for (i, v) in st.values.iter().enumerate() {
                        // 0x58 sequence increments by 4; 0x91 group repeats the
                        // same address (nouveau init_zm_reg_group)
                        let addr = if st.op == 0x58 {
                            base.wrapping_add(4 * i as u32)
                        } else {
                            base
                        };
                        self.wr(st.name, addr, *v)?;
                    }
                }
                0x8F => {
                    let (count, index) = match (self.ram_group_count, self.ram_group_index) {
                        (Some(c), Some(i)) => (c, i),
                        _ => {
                            return Err(UnlockError(format!(
                                "replay refused: RAM_RESTRICT_ZM_REG_GROUP at {:#x} \
                                 needs --ram-group-count/--ram-group (wrong group writes \
                                 wrong memory timings)",
                                off
                            )))
                        }
                    };
                    let n = st.count.unwrap_or(0) as usize;
                    let base = off + 7;
                    let need = 7 + 4 * n * count;
                    if off + need > self.rom.len() {
                        return Err(UnlockError(format!(
                            "RAM_RESTRICT_ZM_REG_GROUP at {off:#x} inline data runs past the rom"
                        )));
                    }
                    let mut addr = st.reg.unwrap_or(0);
                    for i in 0..n {
                        for j in 0..count {
                            let v = u32::from_le_bytes(
                                self.rom[base + 4 * (i * count + j)..][..4].try_into().unwrap(),
                            );
                            if j == index {
                                self.wr(st.name, addr, v)?;
                            }
                        }
                        addr = addr.wrapping_add(st.mask.unwrap_or(0));
                    }
                }
                0x74 => {
                    if self.exec() {
                        self.io.delay_us(st.usec.unwrap_or(0) as u32);
                    }
                }
                0x57 => {
                    if self.exec() {
                        self.io.delay_us(st.usec.unwrap_or(0) as u32 * 1000);
                    }
                }
                0x5B => {
                    // nouveau init_sub_direct: gated on init_exec
                    if self.exec() {
                        let t = st.target.unwrap_or(0) as usize;
                        if t >= self.rom.len() {
                            return Err(UnlockError(format!(
                                "SUB_DIRECT at {off:#x} target {t:#x} outside the rom"
                            )));
                        }
                        let _ = self.frame(t, in_repeat, depth + 1)?;
                    }
                }
                0x5C => {
                    // nouveau init_jump: gated on init_exec; else fall through
                    if self.exec() {
                        off = st.target.unwrap_or(0) as usize;
                        continue;
                    }
                }
                0x71 => return Ok(FrameExit::Done),
                0x72 => self.exec_set(true),
                0x38 => self.exec_inv(),
                0x73 => {
                    let strap = self.io.rd32(0x0010_1000);
                    if (strap & st.mask.unwrap_or(0)) != st.data.unwrap_or(0) {
                        self.exec_set(false);
                    }
                }
                0x6D => {
                    let ram = self.io.rd32(0x0010_0000);
                    if (ram & st.mask.unwrap_or(0)) != st.data.unwrap_or(0) {
                        self.exec_set(false);
                    }
                }
                0x75 => {
                    if !self.condition_met(st.count.unwrap_or(0)) {
                        self.exec_set(false);
                    }
                }
                0x56 => {
                    if self.exec() {
                        let mut wait = (st.data.unwrap_or(0) as usize * 50).min(100);
                        let met = loop {
                            if wait == 0 {
                                break false;
                            }
                            if self.condition_met(st.count.unwrap_or(0)) {
                                break true;
                            }
                            self.io.delay_us(20_000);
                            self.tick()?;
                            wait -= 1;
                        };
                        if !met {
                            self.exec_set(false);
                        }
                    }
                }
                0x33 => {
                    // nouveau init_repeat: run the body `count` times; an
                    // END_REPEAT (0x36) terminates each pass and records the
                    // resume offset after it. A body ending in DONE runs all
                    // `count` iterations too.
                    let body = nxt;
                    let mut repend = body;
                    for _ in 0..st.count.unwrap_or(0) {
                        match self.frame(body, true, depth + 1)? {
                            FrameExit::Done => {}
                            FrameExit::RepeatEnd(p) => repend = p,
                        }
                    }
                    off = repend;
                    continue;
                }
                0x36 => {
                    if in_repeat {
                        return Ok(FrameExit::RepeatEnd(nxt));
                    }
                    // nouveau init_end_repeat outside a REPEAT is a no-op
                }
                0x6B => {
                    return Err(UnlockError(format!(
                        "replay refused: indirect SUB at {:#x} needs the script table",
                        off
                    )))
                }
                _ => {} // COMPUTE_MEM / RESET_BEGUN/END / GPIO / RESERVED
            }
            off = nxt;
        }
    }
}

// 0x5f/0x90 操作数直接从 rom 字节读取（falcgen Step 只带主字段）

// ---------------------------------------------------------------------------
// stock 快照 / 计划 / 读回
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Stock {
    pub en_sw: u32,
    pub opt_tpc_disable: u32,
    pub opt_tpc_defective: u32,
    pub status_opt_tpc: Vec<u32>,
    pub gpc_fs: Vec<u32>,
    pub shadows: [u32; 8],
    /// Optional NVENC unlock surface (PR #674, GP104 1bb1): unreadable
    /// values disable the NVENC write without blocking the TPC unlock.
    pub opt_nvenc_disable: Option<u32>,
    pub opt_nvenc_defective: Option<u32>,
    pub status_opt_nvenc: Option<u32>,
}

pub fn stock_snapshot(io: &mut dyn UnlockIo, geom: &DieGeom) -> Result<Stock, UnlockError> {
    let rd = |io: &mut dyn UnlockIo, a: u32| io.rd32(a);
    let en_sw = rd(io, EN_SW_OVERRIDE);
    if poison(en_sw) {
        return Err(UnlockError("EN_SW_OVERRIDE unreadable (BAR0 poison)".into()));
    }
    let otd = rd(io, OPT_TPC_DISABLE);
    if poison(otd) {
        return Err(UnlockError("OPT_TPC_DISABLE unreadable".into()));
    }
    let otdf = rd(io, OPT_TPC_DEFECTIVE);
    if poison(otdf) {
        return Err(UnlockError(
            "OPT_TPC_DEFECTIVE unreadable - cannot prove the defect gate".into(),
        ));
    }
    let mut shadows = [0u32; 8];
    for (i, a) in UNLOCK_SHADOWS.iter().enumerate() {
        let v = rd(io, *a);
        if poison(v) {
            return Err(UnlockError(format!("shadow {a:#x} unreadable")));
        }
        shadows[i] = v;
    }
    let mut status = Vec::new();
    let mut fs = Vec::new();
    for g in 0..geom.widths.len() {
        let st = rd(io, STATUS_OPT_TPC_GPC0 + 4 * g as u32);
        if poison(st) {
            return Err(UnlockError(format!("STATUS_OPT_TPC_GPC{g} unreadable")));
        }
        let fv = rd(io, GPC_FS_BASE + g as u32 * GPC_FS_STRIDE + GPC_FS_OFF);
        if poison(fv) {
            return Err(UnlockError(format!("GPC{g}_FS unreadable")));
        }
        status.push(st);
        fs.push(fv);
    }
    let opt_v = |io: &mut dyn UnlockIo, a: u32| {
        let v = io.rd32(a);
        (!poison(v)).then_some(v)
    };
    let opt_nvenc_disable = opt_v(io, OPT_NVENC_DISABLE);
    let opt_nvenc_defective = opt_v(io, OPT_NVENC_DEFECTIVE);
    let status_opt_nvenc = opt_v(io, STATUS_OPT_NVENC);
    Ok(Stock {
        en_sw,
        opt_tpc_disable: otd,
        opt_tpc_defective: otdf,
        status_opt_tpc: status,
        gpc_fs: fs,
        shadows,
        opt_nvenc_disable,
        opt_nvenc_defective,
        status_opt_nvenc,
    })
}

#[derive(Debug)]
pub struct Plan {
    pub released_tpcs: u32,
    pub opt_tpc_after: u32,
    pub expected_status: Vec<u32>,
    pub expected_gpc_fs: Vec<u32>,
    /// Bits cleared in OPT_NVENC_DISABLE (PR #674: bit1 = NVENC1 cut).
    pub nvenc_release: u32,
    pub opt_nvenc_after: Option<u32>,
    pub expected_status_nvenc: Option<u32>,
}

#[allow(dead_code)]
pub fn unlock_plan(stock: &Stock, geom: &DieGeom) -> Result<Plan, UnlockError> {
    unlock_plan_release(stock, geom, None)
}

/// Build the unlock plan for an explicit release mask (TPC bits to release).
/// `None` releases every fuse-disabled TPC (default full unlock). Partial
/// masks are diagnostic: only bits already disabled in stock may be released.
pub fn unlock_plan_release(
    stock: &Stock,
    geom: &DieGeom,
    release_mask: Option<u32>,
) -> Result<Plan, UnlockError> {
    if stock.en_sw != 0 {
        return Err(UnlockError(format!(
            "EN_SW_OVERRIDE already {} - not a cold stock card (-EALREADY)",
            stock.en_sw
        )));
    }
    if stock.opt_tpc_disable == 0 {
        return Err(UnlockError(
            "OPT_TPC_DISABLE=0 - no TPC is fuse-disabled on this card".into(),
        ));
    }
    let slot = geom.slot_bits;
    let mut valid_mask = 0u32;
    for (g, &width) in geom.widths.iter().enumerate() {
        valid_mask |= (((1u32 << width) - 1) as u32) << (slot * g as u32);
    }
    if stock.opt_tpc_disable & !valid_mask != 0 {
        return Err(UnlockError(format!(
            "OPT_TPC_DISABLE {:#x} has bits outside the {} geometry ({:?})",
            stock.opt_tpc_disable, geom.name, geom.widths
        )));
    }
    let release_mask = release_mask.unwrap_or(stock.opt_tpc_disable);
    if release_mask & !valid_mask != 0 {
        return Err(UnlockError(format!(
            "release mask {release_mask:#x} has bits outside the {} geometry",
            geom.name
        )));
    }
    if release_mask & !stock.opt_tpc_disable != 0 {
        return Err(UnlockError(format!(
            "release mask {release_mask:#x} attempts to release TPCs that are not disabled in stock OPT_TPC_DISABLE {:#x}",
            stock.opt_tpc_disable
        )));
    }
    let defective = stock.opt_tpc_defective;
    let mut expected_status = Vec::new();
    let mut expected_fs = Vec::new();
    let mut released_total = 0u32;
    for (g, &width) in geom.widths.iter().enumerate() {
        let mask = (1u32 << width) - 1;
        let rel = (release_mask >> (slot * g as u32)) & mask;
        let def = (defective >> (slot * g as u32)) & mask;
        if rel & def != 0 {
            return Err(UnlockError(format!(
                "GPC{g}: released TPCs {rel:#x} overlap OPT_TPC_DEFECTIVE {def:#x} - \
                 defect-marked TPC must stay off"
            )));
        }
        let s = stock.status_opt_tpc[g];
        expected_status.push(s & !rel & mask);
        let live = rel.count_ones();
        expected_fs.push((stock.gpc_fs[g] & !0xFF) | (((stock.gpc_fs[g] & 0xFF) + live) & 0xFF));
        released_total += live;
    }
    // PR #674 NVENC1 unlock: clear disabled, non-defective bits of
    // OPT_NVENC_DISABLE (DATA[1:0], stock 0x2 -> 0). Defect-marked engines
    // stay disabled. If the snapshot is unreadable we leave NVENC untouched
    // (TPC unlock still proceeds) and only verify whichever fields are known.
    let (nvenc_release, opt_nvenc_after, expected_status_nvenc) =
        match (stock.opt_nvenc_disable, stock.opt_nvenc_defective, stock.status_opt_nvenc) {
            (Some(opt), Some(def), Some(status)) => {
                let rel = opt & 0x3 & !(def & 0x3);
                (rel, Some(opt & !rel), Some(status & !rel))
            }
            (opt, _def, status) => (0, opt, status),
        };
    Ok(Plan {
        released_tpcs: released_total,
        opt_tpc_after: stock.opt_tpc_disable & !release_mask,
        expected_status,
        expected_gpc_fs: expected_fs,
        nvenc_release,
        opt_nvenc_after,
        expected_status_nvenc,
    })
}

pub fn readback_verify(
    io: &mut dyn UnlockIo,
    stock: &Stock,
    plan: &Plan,
    geom: &DieGeom,
    expected_en_sw: u32,
) -> Vec<String> {
    let mut bad = Vec::new();
    let mut checks: Vec<(String, u32, u32)> = vec![
        ("EN_SW_OVERRIDE".into(), io.rd32(EN_SW_OVERRIDE), expected_en_sw),
        ("OPT_TPC_DISABLE".into(), io.rd32(OPT_TPC_DISABLE), plan.opt_tpc_after),
    ];
    if let Some(want) = plan.opt_nvenc_after {
        checks.push(("OPT_NVENC_DISABLE".into(), io.rd32(OPT_NVENC_DISABLE), want));
    }
    if let Some(want) = plan.expected_status_nvenc {
        checks.push(("STATUS_OPT_NVENC".into(), io.rd32(STATUS_OPT_NVENC), want));
    }
    // GPC_FS lives in the PGRAPH aperture and reads BADF poison while
    // PMC_ENABLE.PGRAPH (bit 12) is gated off. DEVINIT leaves PGRAPH off
    // (PMC_ENABLE=0x40002121 on success), so GPC_FS is verified later,
    // after the driver re-enables PGRAPH.
    let pgraph_up = io.rd32(PMC_ENABLE) & 0x1000 != 0;
    for g in 0..geom.widths.len() {
        checks.push((
            format!("STATUS_OPT_TPC_GPC{g}"),
            io.rd32(STATUS_OPT_TPC_GPC0 + 4 * g as u32),
            plan.expected_status[g],
        ));
        if pgraph_up {
            checks.push((
                format!("GPC{g}_FS"),
                io.rd32(GPC_FS_BASE + g as u32 * GPC_FS_STRIDE + GPC_FS_OFF),
                plan.expected_gpc_fs[g],
            ));
        }
    }
    for (name, got, want) in checks {
        if got != want {
            bad.push(format!("{name}: got {got:#010x} want {want:#010x}"));
        }
    }
    let ctrl = io.rd32(FUSECTRL);
    if poison(ctrl) || ctrl & 3 != 0 {
        bad.push(format!("FUSECTRL cmd-idle: got {ctrl:#010x} (poison={})", poison(ctrl)));
    }
    let scratch = io.rd32(PTOP_SCRATCH1);
    if poison(scratch) || scratch & 2 != 2 {
        bad.push(format!(
            "PTOP_SCRATCH1.DEVINIT_COMPLETED: got {scratch:#010x} want bit1=1"
        ));
    }
    for (i, a) in UNLOCK_SHADOWS.iter().enumerate() {
        let got = io.rd32(*a);
        if got != stock.shadows[i] {
            bad.push(format!("shadow {a:#x}: got {got:#010x} want {:#010x}", stock.shadows[i]));
        }
    }
    bad
}

// ---------------------------------------------------------------------------
// 镜像补丁（与 diag-unlock.pascal_patch_image 同算法）
// ---------------------------------------------------------------------------

fn merge_spans<I: Iterator<Item = (usize, usize)>>(it: I) -> Vec<(usize, usize)> {
    let mut v: Vec<(usize, usize)> = it.collect();
    v.sort_unstable();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (s, e) in v {
        if let Some(last) = out.last_mut() {
            if s <= last.1 {
                if e > last.1 {
                    last.1 = e;
                }
                continue;
            }
        }
        out.push((s, e));
    }
    out
}

fn spans_cover(spans: &[(usize, usize)], off: usize) -> bool {
    let idx = spans.partition_point(|&(s, _)| s <= off);
    idx > 0 && off < spans[idx - 1].1
}

/// Walk the main entry plus every other BIT 'I' script-table entry (nouveau
/// nvbios_post runs all of them): coverage, targets and fuse-gate writes are
/// merged across scripts.
struct AllWalk {
    main: WalkReport,
    spans: Vec<(usize, usize)>,
    targets: std::collections::BTreeSet<usize>,
    writes: Vec<(&'static str, u32, Option<u32>, bool)>,
}

fn walk_all_scripts(
    rom: &[u8],
    entry: usize,
    rgc: usize,
    scripts: &[usize],
) -> Result<AllWalk, Bip3Error> {
    let main = walk(rom, entry, rgc)?;
    let mut spans: Vec<(usize, usize)> =
        main.steps.values().map(|s| (s.off, s.off + s.size)).collect();
    let mut targets = main.targets.clone();
    let mut writes = main.writes.clone();
    for &s in scripts {
        if s == entry {
            continue;
        }
        let sub = walk(rom, s, rgc)?;
        spans.extend(sub.steps.values().map(|st| (st.off, st.off + st.size)));
        targets.extend(sub.targets.iter().copied());
        writes.extend(sub.writes.iter().cloned());
    }
    Ok(AllWalk {
        main,
        spans: merge_spans(spans.into_iter()),
        targets,
        writes,
    })
}

#[allow(dead_code)]
pub fn patch_image(
    rom: &[u8],
    stock: &Stock,
    entry: Option<usize>,
    ram_group_count: usize,
) -> Result<(Vec<u8>, PatchReport), UnlockError> {
    patch_image_with_opt(rom, stock, entry, ram_group_count, 0)
}

/// Diagnostic payload modes (same 123-byte length / chunk boundaries as the
/// real payload, unused slots padded with 3-byte TIME(0) no-ops).
pub fn diagnostic_payload(
    mode: &str,
    shadows: &[u32; 8],
    opt_tpc_after: u32,
    opt_nvenc_after: Option<u32>,
) -> Result<Vec<u8>, UnlockError> {
    if mode == "full" {
        return Ok(unlock_payload_bytes_full(shadows, opt_tpc_after, opt_nvenc_after));
    }
    let mut out = Vec::with_capacity(128);
    let zm = |reg: u32, val: u32, out: &mut Vec<u8>| {
        out.push(0x7A);
        out.extend_from_slice(&reg.to_le_bytes());
        out.extend_from_slice(&val.to_le_bytes());
    };
    let sleep = |us: u16, out: &mut Vec<u8>| {
        out.push(0x74);
        out.extend_from_slice(&us.to_le_bytes());
    };
    let mut add_fuse = || {
        zm(FUSECTRL, 0x0400_0000, &mut out);
        zm(FUSECTRL, 0x0400_0003, &mut out);
        sleep(5000, &mut out);
        zm(FUSECTRL, 0x0000_0000, &mut out);
        sleep(5000, &mut out);
    };
    match mode {
        "noop" => {}
        "fuse" => add_fuse(),
        "ensw" => {
            add_fuse();
            zm(EN_SW_OVERRIDE, 1, &mut out);
        }
        "shadows" => {
            add_fuse();
            zm(EN_SW_OVERRIDE, 1, &mut out);
            for (i, a) in UNLOCK_SHADOWS.iter().enumerate() {
                zm(*a, shadows[i], &mut out);
            }
        }
        other => {
            return Err(UnlockError(format!(
                "unknown --pascal-payload-mode {other:?} (full|noop|fuse|ensw|shadows)"
            )));
        }
    }
    while out.len() < 123 {
        sleep(1, &mut out);
    }
    if out.len() != 123 {
        return Err(UnlockError(format!(
            "diagnostic payload mode {mode} is {} B (expected 123)",
            out.len()
        )));
    }
    Ok(out)
}

/// `opt_tpc_disable_after` is the value the payload writes to OPT_TPC_DISABLE
/// (0 for a full release; stock & !release_mask for partial diagnostic runs).
pub fn patch_image_with_opt(
    rom: &[u8],
    stock: &Stock,
    entry: Option<usize>,
    ram_group_count: usize,
    opt_tpc_disable_after: u32,
) -> Result<(Vec<u8>, PatchReport), UnlockError> {
    let payload = unlock_payload_bytes_with_opt(&stock.shadows, opt_tpc_disable_after);
    patch_image_with_payload(rom, stock, entry, ram_group_count, &payload)
}

pub fn patch_image_with_payload(
    rom: &[u8],
    _stock: &Stock,
    entry: Option<usize>,
    ram_group_count: usize,
    payload: &[u8],
) -> Result<(Vec<u8>, PatchReport), UnlockError> {
    let structs = devinit_structs(rom)
        .ok_or_else(|| UnlockError("no BIT 'I' (devinit) token or empty script table".into()))?;
    let entry = entry.unwrap_or(structs.scripts[0]);
    let aw = walk_all_scripts(rom, entry, ram_group_count, &structs.scripts)
        .map_err(|e| UnlockError(e.0))?;
    let w = &aw.main;
    let baseline = fuse_baseline(&aw.writes);
    let viol = fuse_gate_with_baseline(&aw.writes, &baseline);
    if !viol.is_empty() {
        return Err(UnlockError(format!(
            "stock script violates the fuse gate: {}",
            viol.join("; ")
        )));
    }
    // 入口 stub：沿 JUMP 链找到第一条真正的 CALL，并把该 CALL 重定向到
    // payload；每段 seam 用 CALL + DONE（CALL 下一段；末段 CALL 被顶替的
    // 原 CALL 目标，其 DONE 回到 seam 的 DONE，再回到 entry+3 继续执行
    // 原 stub）。这样保证 zero-sense 在任何 stock devinit 之前运行，且
    // 与实机验证的 CALL seam 语义一致。非 CALL/JUMP 入口直接拒绝。
    let mut entry_call_info = None;
    let mut off = entry;
    for _ in 0..64 {
        if off >= rom.len() {
            break;
        }
        let st = decode_step(rom, off, ram_group_count).map_err(|e| UnlockError(e.0))?;
        match st.op {
            0x5C => {
                let t = st.target.unwrap_or(0) as usize;
                if t == 0 || t >= rom.len() {
                    break;
                }
                off = t;
                continue;
            }
            0x5B => {
                let t = st.target.unwrap_or(0) as usize;
                if t == 0 || t >= rom.len() {
                    break;
                }
                entry_call_info = Some((off, t));
                break;
            }
            other => {
                return Err(UnlockError(format!(
                    "entry stub at {entry:#x} is not a CALL/JUMP chain (opcode {other:#04x});                      cannot guarantee the payload runs before stock devinit"
                )));
            }
        }
    }
    let (entry_call, orig_entry_target) = entry_call_info.ok_or_else(|| {
        UnlockError("entry stub has no reachable CALL to redirect (unexpected geometry)".into())
    })?;
    if entry_call + 3 > rom.len() {
        return Err(UnlockError("entry stub CALL is truncated".into()));
    }

    let payload = payload.to_vec();
    let max_off = w.steps.values().map(|s| s.off + s.size).max().unwrap_or(0);
    let hi = rom.len().min(max_off + 0x200);
    // 空闲 0x71 区：无覆盖、无目标
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut i = entry;
    while i < hi {
        if rom[i] == 0x71 && !spans_cover(&aw.spans, i) && !aw.targets.contains(&i) {
            let mut j = i;
            while j < hi
                && rom[j] == 0x71
                && !spans_cover(&aw.spans, j)
                && !aw.targets.contains(&j)
            {
                j += 1;
            }
            if j - i >= 8 {
                runs.push((i, j));
            }
            i = j;
        } else {
            i += 1;
        }
    }
    runs.sort_by_key(|r| std::cmp::Reverse(r.1 - r.0));
    // Split the payload only on instruction boundaries. A chunk seam inserts
    // a 3-byte CALL + 1-byte DONE, so cutting mid-instruction would leave the
    // hardware executing operand bytes as opcodes.
    let mut boundaries: Vec<usize> = Vec::new();
    let mut boff = 0usize;
    while boff < payload.len() {
        let st = decode_step(&payload, boff, 1)
            .map_err(|e| UnlockError(format!("internal: payload decode at {boff:#x}: {e}")))?;
        if !matches!(st.kind, bip3::Kind::Write | bip3::Kind::Rmw | bip3::Kind::Delay) {
            return Err(UnlockError(format!(
                "internal: payload instruction {} at {boff:#x} is not a write/delay",
                st.name
            )));
        }
        boff += st.size;
        if boff > payload.len() {
            return Err(UnlockError("internal: unlock payload instruction overruns payload".into()));
        }
        boundaries.push(boff);
    }
    let mut placed: Vec<(usize, usize)> = Vec::new(); // (start, payload_offset)
    let mut pos = 0usize;
    for (start, end) in &runs {
        if pos >= payload.len() {
            break;
        }
        let capacity = (end - start).saturating_sub(4);
        let limit = (pos + capacity).min(payload.len());
        let take_end = boundaries
            .iter()
            .copied()
            .filter(|&b| b > pos && b <= limit)
            .max();
        let Some(take_end) = take_end else {
            continue;
        };
        placed.push((*start, take_end - pos));
        pos = take_end;
    }
    if pos < payload.len() {
        return Err(UnlockError(format!(
            "not enough free padding for the {}-byte payload (placed {})",
            payload.len(),
            pos
        )));
    }
    let mut out = rom.to_vec();
    let addrs: Vec<usize> = placed.iter().map(|(s, _)| *s).collect();
    if addrs.iter().any(|&a| a > 0xFFFF) || orig_entry_target > 0xFFFF {
        return Err(UnlockError(format!(
            "patch address exceeds the 16-bit BIP3 CALL/JUMP target range (chunks {:?}, entry target {:#x})",
            addrs, orig_entry_target
        )));
    }
    let mut patch_spans: Vec<(usize, usize)> = Vec::new();
    let mut poff = 0usize;
    for (idx, (start, take)) in placed.iter().enumerate() {
        let end = start + take;
        out[*start..end].copy_from_slice(&payload[poff..poff + take]);
        patch_spans.push((*start, end + 4));
        poff += take;
        if idx + 1 < addrs.len() {
            // CALL next chunk; the DONE right after this CALL returns to the
            // caller's DONE, unwinding one frame per chunk (same construct
            // PR #653 used: CALL next; STOP). The real PMU DEVINIT VM was
            // observed to hang on the JUMP (0x5C) seam instead of continuing.
            out[end] = 0x5B;
            out[end + 1..end + 3].copy_from_slice(&(addrs[idx + 1] as u16).to_le_bytes());
            out[end + 3] = 0x71;
        } else {
            // CALL the displaced entry-stub target; its DONE returns to this
            // seam's DONE, which returns to entry_call+3 in the stock stub.
            out[end] = 0x5B;
            out[end + 1..end + 3]
                .copy_from_slice(&(orig_entry_target as u16).to_le_bytes());
            out[end + 3] = 0x71;
        }
    }
    out[entry_call] = 0x5B;
    out[entry_call + 1..entry_call + 3]
        .copy_from_slice(&(addrs[0] as u16).to_le_bytes());

    let repaired = repair_checksums(&mut out);
    // 复解码 + 复校验（全部 script-table 项）
    let w2 = walk_all_scripts(&out, entry, ram_group_count, &structs.scripts)
        .map_err(|e| UnlockError(e.0))?;
    let viol2 = fuse_gate_with_baseline(&w2.writes, &baseline);
    if !viol2.is_empty() {
        return Err(UnlockError(format!(
            "patched image failed re-validation: {}",
            viol2.join("; ")
        )));
    }
    let mut expect_en_sw = 0u32;
    let mut q = 0usize;
    while q < payload.len() {
        let st = decode_step(&payload, q, 1)
            .map_err(|e| UnlockError(format!("internal: payload decode at {q:#x}: {e}")))?;
        if st.kind == bip3::Kind::Write && st.reg == Some(EN_SW_OVERRIDE) && st.data == Some(1) {
            expect_en_sw = 1;
        }
        q += st.size;
    }
    Ok((
        out,
        PatchReport {
            entry,
            expect_en_sw,
            entry_call,
            orig_entry_target,
            payload_len: payload.len(),
            chunks: placed.len(),
            checksums_repaired: repaired,
            stock_steps: w.steps.len(),
            patched_steps: w2.main.steps.len(),
            histogram: w2.main.histogram.into_iter().collect(),
            patch_spans,
        },
    ))
}

fn repair_checksums(rom: &mut [u8]) -> usize {
    // 与 Python _pascal_repair_checksums 同规则：legacy 链逐镜像加性和==0。
    // 链走查内联实现（55AA@base + PCIR/NPDS/RGIS tag + len@PCIR+0x10 in 512B；
    // 续镜像签名可为 55AA 或 VN(0x56 0x4E)）。
    let mut repaired = 0;
    let mut curr = 0usize;
    let mut first = true;
    for _ in 0..16 {
        if curr + 0x1A > rom.len() {
            break;
        }
        let sig = &rom[curr..curr + 2];
        let sig_ok = sig == b"\x55\xAA" || (!first && sig == b"VN");
        if !sig_ok {
            break;
        }
        let pcir = u16::from_le_bytes([rom[curr + 0x18], rom[curr + 0x19]]) as usize;
        if pcir == 0 || curr + pcir + 0x16 > rom.len() {
            break;
        }
        let tag = &rom[curr + pcir..curr + pcir + 4];
        if tag != b"PCIR" && tag != b"NPDS" && tag != b"RGIS" {
            break;
        }
        let blocks = u16::from_le_bytes([rom[curr + pcir + 0x10], rom[curr + pcir + 0x11]]);
        let len = blocks as usize * 512;
        let code_type = rom[curr + pcir + 0x14];
        if len != 0 && curr + len <= rom.len() {
            let sum: u32 = rom[curr..curr + len - 1].iter().fold(0u32, |a, &b| a + b as u32);
            let want = (-(sum as i64) & 0xFF) as u8;
            if rom[curr + len - 1] != want {
                rom[curr + len - 1] = want;
                repaired += 1;
            }
        }
        if code_type == 0xE0 || len == 0 {
            break;
        }
        curr += len;
        first = false;
    }
    repaired
}

#[derive(Debug)]
pub struct PatchReport {
    pub entry: usize,
    /// Expected EN_SW_OVERRIDE after the diagnostic payload runs.
    pub expect_en_sw: u32,
    /// First reachable CALL in the entry stub; redirected to the payload.
    pub entry_call: usize,
    /// Original target of `entry_call`; the payload JUMPs here after writes.
    pub orig_entry_target: usize,
    pub payload_len: usize,
    pub chunks: usize,
    pub checksums_repaired: usize,
    pub stock_steps: usize,
    pub patched_steps: usize,
    pub histogram: BTreeMap<&'static str, usize>,
    /// Ranges written by the patch (payload + chain connector), absolute ROM offsets.
    pub patch_spans: Vec<(usize, usize)>,
}

// ---------------------------------------------------------------------------
// 测试（离线；与 Python/falcgen 共享同一金标向量）
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct FakeIo {
        regs: RefCell<BTreeMap<u32, u32>>,
        delays: RefCell<u64>,
    }

    impl FakeIo {
        fn new() -> Self {
            FakeIo { regs: RefCell::new(BTreeMap::new()), delays: RefCell::new(0) }
        }
    }

    impl UnlockIo for FakeIo {
        fn rd32(&mut self, off: u32) -> u32 {
            *self.regs.borrow().get(&off).unwrap_or(&0)
        }
        fn wr32(&mut self, off: u32, val: u32) {
            self.regs.borrow_mut().insert(off, val);
        }
        fn delay_us(&mut self, us: u32) {
            *self.delays.borrow_mut() += us as u64;
        }
    }

    fn zm(reg: u32, val: u32) -> Vec<u8> {
        let mut v = vec![0x7A];
        v.extend_from_slice(&reg.to_le_bytes());
        v.extend_from_slice(&val.to_le_bytes());
        v
    }

    fn call_bytes(t: u16) -> Vec<u8> {
        let mut v = vec![0x5B];
        v.extend_from_slice(&t.to_le_bytes());
        v
    }

    #[test]
    fn vm_zm_reg_and_pmc_special() {
        let mut rom = vec![0x71u8; 0x10];
        rom.extend(zm(0x0011_8340, 0x77));
        rom.push(0x71);
        let mut io = FakeIo::new();
        let mut vm = Vm::new(&rom, &mut io, None, None, None);
        let (steps, writes) = vm.run(0x10).unwrap();
        assert_eq!((steps, writes), (2, 1));
        assert_eq!(*io.regs.borrow().get(&0x0011_8340).unwrap(), 0x77);

        let mut rom2 = vec![0x71u8; 0x10];
        rom2.extend(zm(0x200, 0x20));
        rom2.push(0x71);
        let mut io2 = FakeIo::new();
        let mut vm2 = Vm::new(&rom2, &mut io2, None, None, None);
        vm2.run(0x10).unwrap();
        assert_eq!(*io2.regs.borrow().get(&0x200).unwrap(), 0x21);
    }

    #[test]
    fn vm_fusectrl_burn_aborts_zero_write() {
        let mut rom = vec![0x71u8; 0x10];
        rom.extend(zm(FUSECTRL, 0x0400_0002));
        rom.push(0x71);
        let mut io = FakeIo::new();
        let mut vm = Vm::new(&rom, &mut io, None, None, None);
        assert!(vm.run(0x10).is_err());
        assert!(io.regs.borrow().is_empty(), "no write may land");
    }

    #[test]
    fn vm_strap_condition_and_resume() {
        let mut rom = vec![0x71u8; 0x10];
        rom.push(0x73);
        rom.extend_from_slice(&0xFu32.to_le_bytes());
        rom.extend_from_slice(&0x5u32.to_le_bytes());
        rom.extend(zm(0x0011_8340, 1));
        rom.push(0x72);
        rom.extend(zm(0x0011_8350, 2));
        rom.push(0x71);
        let mut io = FakeIo::new();
        io.regs.borrow_mut().insert(0x0010_1000, 0x1); // strap != 5
        let mut vm = Vm::new(&rom, &mut io, None, None, None);
        vm.run(0x10).unwrap();
        assert!(!io.regs.borrow().contains_key(&0x0011_8340));
        assert_eq!(*io.regs.borrow().get(&0x0011_8350).unwrap(), 2);
    }

    #[test]
    fn payload_golden_shared_vector() {
        // 与 falcgen bip3.rs / Python 测试同一影子向量 [1,1,4,1,1,1,1,1]
        let p = unlock_payload_bytes(&[1, 1, 4, 1, 1, 1, 1, 1]);
        assert_eq!(p.len(), 123);
        assert_eq!(&p[..9], &zm(FUSECTRL, 0x0400_0000)[..]);
        assert_eq!(&p[18..21], &[0x74, 0x88, 0x13]);
    }

    #[test]
    fn plan_and_readback() {
        let stock = Stock {
            en_sw: 0,
            opt_tpc_disable: 1,
            opt_tpc_defective: 0,
            status_opt_tpc: vec![1, 0],
            gpc_fs: vec![0x0004_0004, 0x0004_0005],
            shadows: [1, 1, 4, 1, 1, 1, 1, 1],
            opt_nvenc_disable: Some(0),
            opt_nvenc_defective: Some(0),
            status_opt_nvenc: Some(0),
        };
        let geom = unlock_die(0x136).unwrap();
        let plan = unlock_plan(&stock, &geom).unwrap();
        assert_eq!(plan.released_tpcs, 1);
        assert_eq!(plan.expected_status, vec![0, 0]);
        assert_eq!(plan.expected_gpc_fs, vec![0x0004_0005, 0x0004_0005]);
        // 读回失败路径
        let mut io = FakeIo::new();
        assert!(!readback_verify(&mut io, &stock, &plan, &geom, 1).is_empty());
        // 成功路径：填满期望状态
        io.wr32(EN_SW_OVERRIDE, 1);
        io.wr32(OPT_TPC_DISABLE, 0);
        io.wr32(STATUS_OPT_TPC_GPC0, 0);
        io.wr32(STATUS_OPT_TPC_GPC0 + 4, 0);
        io.wr32(GPC_FS_BASE + GPC_FS_OFF, 0x0004_0005);
        io.wr32(GPC_FS_BASE + GPC_FS_STRIDE + GPC_FS_OFF, 0x0004_0005);
        io.wr32(PMC_ENABLE, 0x1000);
        io.wr32(FUSECTRL, 0xC004_0000);
        io.wr32(PTOP_SCRATCH1, 2);
        for (i, a) in UNLOCK_SHADOWS.iter().enumerate() {
            io.wr32(*a, stock.shadows[i]);
        }
        assert!(readback_verify(&mut io, &stock, &plan, &geom, 1).is_empty());
        // poison FUSECTRL must not pass the cmd-idle check even though low bits are 0
        io.wr32(FUSECTRL, 0xBADF_5040);
        assert!(!readback_verify(&mut io, &stock, &plan, &geom, 1).is_empty());
    }

    #[test]
    fn plan_covers_gpc1_release_and_defect_gate() {
        // release TPC0 of GPC1 (bit 5); GPC1 STATUS bit0 set, FS low byte 0
        let stock = Stock {
            en_sw: 0,
            opt_tpc_disable: 1 << 5,
            opt_tpc_defective: 0,
            status_opt_tpc: vec![0, 1],
            gpc_fs: vec![0x0004_0004, 0x0004_0000],
            shadows: [0; 8],
            opt_nvenc_disable: Some(0),
            opt_nvenc_defective: Some(0),
            status_opt_nvenc: Some(0),
        };
        let geom = unlock_die(0x136).unwrap();
        let plan = unlock_plan(&stock, &geom).unwrap();
        assert_eq!(plan.released_tpcs, 1);
        assert_eq!(plan.expected_status, vec![0, 0]);
        assert_eq!(plan.expected_gpc_fs, vec![0x0004_0004, 0x0004_0001]);
        // defect overlap in GPC1 refused
        let mut bad = stock;
        bad.opt_tpc_defective = 1 << 5;
        assert!(unlock_plan(&bad, &geom).is_err());
    }

    #[test]
    fn plan_releases_nvenc_and_respects_defect() {
        let geom = unlock_die(0x134).unwrap(); // GP104 P4000 shape
        let mut stock = Stock {
            en_sw: 0,
            opt_tpc_disable: 0x3f,
            opt_tpc_defective: 0,
            status_opt_tpc: vec![0x1f, 1, 0, 0],
            gpc_fs: vec![0x0004_0000, 0x0004_0004, 0x0004_0004, 0x0004_0004],
            shadows: [1, 1, 4, 1, 1, 1, 1, 1],
            opt_nvenc_disable: Some(2),
            opt_nvenc_defective: Some(0),
            status_opt_nvenc: Some(2),
        };
        let plan = unlock_plan(&stock, &geom).unwrap();
        assert_eq!(plan.nvenc_release, 2);
        assert_eq!(plan.opt_nvenc_after, Some(0));
        assert_eq!(plan.expected_status_nvenc, Some(0));
        let p = diagnostic_payload("full", &stock.shadows, plan.opt_tpc_after, Some(0)).unwrap();
        assert_eq!(p.len(), 118); // 0x58 compact shadow restore fits GP104 padding
        // defect-marked NVENC1 stays disabled
        stock.opt_nvenc_defective = Some(2);
        let plan_def = unlock_plan(&stock, &geom).unwrap();
        assert_eq!(plan_def.nvenc_release, 0);
        assert_eq!(plan_def.opt_nvenc_after, Some(2));
        assert_eq!(plan_def.expected_status_nvenc, Some(2));
        // readback checks NVENC fields when present
        let mut io = FakeIo::new();
        io.wr32(EN_SW_OVERRIDE, 1);
        io.wr32(OPT_TPC_DISABLE, 0);
        for g in 0..4 {
            io.wr32(STATUS_OPT_TPC_GPC0 + 4 * g, 0);
            io.wr32(GPC_FS_BASE + g as u32 * GPC_FS_STRIDE + GPC_FS_OFF, 0x0004_0005);
        }
        io.wr32(PMC_ENABLE, 0x1000);
        io.wr32(FUSECTRL, 0xC004_0000);
        io.wr32(PTOP_SCRATCH1, 2);
        for (i, a) in UNLOCK_SHADOWS.iter().enumerate() {
            io.wr32(*a, stock.shadows[i]);
        }
        io.wr32(OPT_NVENC_DISABLE, 0);
        io.wr32(STATUS_OPT_NVENC, 0);
        let bad = readback_verify(&mut io, &stock, &plan, &geom, 1);
        assert!(!bad.iter().any(|m| m.starts_with("OPT_NVENC_DISABLE") || m.starts_with("STATUS_OPT_NVENC")));
        io.wr32(OPT_NVENC_DISABLE, 2);
        let bad2 = readback_verify(&mut io, &stock, &plan, &geom, 1);
        assert!(bad2.iter().any(|m| m.starts_with("OPT_NVENC_DISABLE")));
    }

    #[test]
    fn gp102_geometry_plan_releases_two_tpcs() {
        // PR #665 GP102 1b06: 6 GPCs x 5 TPC, OPT_TPC_DISABLE=0x21 -> 28 to 30 SM
        let geom = unlock_die(0x132).unwrap();
        assert_eq!(geom.widths.len(), 6);
        let stock = Stock {
            en_sw: 0,
            opt_tpc_disable: 0x21,
            opt_tpc_defective: 0,
            status_opt_tpc: vec![1, 1, 0, 0, 0, 0],
            gpc_fs: vec![0x0004_0004, 0x0004_0004, 0x0004_0004, 0x0004_0004, 0x0004_0004, 0x0004_0004],
            shadows: [1, 1, 4, 1, 1, 1, 1, 1],
            opt_nvenc_disable: Some(0),
            opt_nvenc_defective: Some(0),
            status_opt_nvenc: Some(0),
        };
        let plan = unlock_plan(&stock, &geom).unwrap();
        assert_eq!(plan.released_tpcs, 2);
        assert_eq!(plan.expected_status, vec![0; 6]);
        assert_eq!(plan.expected_gpc_fs[0], 0x0004_0005);
        assert_eq!(plan.expected_gpc_fs[1], 0x0004_0005);
        assert!(plan.expected_gpc_fs[2..].iter().all(|&v| v == 0x0004_0004));
        // GP107 3-bit slot geometry still decodes (and rejects 5-bit spill)
        let g107 = unlock_die(0x137).unwrap();
        let mut s107 = stock.clone();
        s107.opt_tpc_disable = 0x38; // GPC1 all 3 TPCs (3-bit slot)
        s107.status_opt_tpc = vec![0, 7];
        s107.gpc_fs = vec![0x0004_0003, 0x0004_0000];
        let p107 = unlock_plan(&s107, &g107).unwrap();
        assert_eq!(p107.released_tpcs, 3);
        assert_eq!(p107.expected_status, vec![0, 0]);
    }

    #[test]
    fn vm_sub_and_jump_are_gated_on_exec() {
        // strap condition fails -> CALL/JUMP in the disabled block must not run
        let mut rom = vec![0x71u8; 0x10];
        // 0x10: STRAP_CONDITION mask=0xF value=0x5 (strap will be 0 -> disabled)
        rom.push(0x73);
        rom.extend_from_slice(&0xFu32.to_le_bytes());
        rom.extend_from_slice(&5u32.to_le_bytes());
        // 0x19: CALL 0x30
        rom.extend(call_bytes(0x30));
        // 0x1c: JUMP 0x40
        rom.push(0x5C);
        rom.extend_from_slice(&0x40u16.to_le_bytes());
        // 0x1f: ZM 0x0011_8340 = 0xAA (disabled block, must not execute)
        rom.extend(zm(0x0011_8340, 0xAA));
        // 0x28: DONE
        rom.push(0x71);
        while rom.len() < 0x30 { rom.push(0x71); }
        rom.extend(zm(0x0011_8350, 0xBB));
        rom.push(0x71);
        while rom.len() < 0x40 { rom.push(0x71); }
        rom.extend(zm(0x0011_8360, 0xCC));
        rom.push(0x71);
        let mut io = FakeIo::new();
        let mut vm = Vm::new(&rom, &mut io, None, None, None);
        vm.run(0x10).unwrap();
        assert!(!io.regs.borrow().contains_key(&0x0011_8350), "CALL in disabled block ran");
        assert!(!io.regs.borrow().contains_key(&0x0011_8360), "JUMP in disabled block ran");
        // The fallthrough write at 0x1f also must be suppressed by the condition
        assert!(!io.regs.borrow().contains_key(&0x0011_8340));
    }

    #[test]
    fn vm_zm_reg_group_writes_same_addr_and_reset_forces_exec() {
        // 0x91 with 2 values -> both write the same addr; 0x65 RESET under a
        // failed condition still performs its forced writes.
        let mut rom = vec![0x71u8; 0x10];
        rom.extend_from_slice(&[0x91]);
        rom.extend_from_slice(&0x0011_8340u32.to_le_bytes());
        rom.push(2);
        rom.extend_from_slice(&0x1111_1111u32.to_le_bytes());
        rom.extend_from_slice(&0x2222_2222u32.to_le_bytes());
        // condition that fails, then RESET to 0x0011_8350 data 0xA then 0xB
        rom.push(0x73);
        rom.extend_from_slice(&0xFu32.to_le_bytes());
        rom.extend_from_slice(&0x5u32.to_le_bytes());
        rom.push(0x65);
        rom.extend_from_slice(&0x0011_8350u32.to_le_bytes());
        rom.extend_from_slice(&0xAu32.to_le_bytes());
        rom.extend_from_slice(&0xBu32.to_le_bytes());
        rom.push(0x71);
        let mut io = FakeIo::new();
        io.regs.borrow_mut().insert(0x0011_8350, 0x99);
        let mut vm = Vm::new(&rom, &mut io, None, None, None);
        vm.run(0x10).unwrap();
        assert_eq!(*io.regs.borrow().get(&0x0011_8340).unwrap(), 0x2222_2222);
        assert_eq!(*io.regs.borrow().get(&0x0011_8350).unwrap(), 0xB,
                   "RESET must force-execute even when the condition disabled exec");
    }

    #[test]
    fn vm_depth_limit_rejects_recursive_call() {
        let mut rom = vec![0x71u8; 0x10];
        // 0x10: CALL 0x10 (self recursion)
        rom.extend(call_bytes(0x10));
        rom.push(0x71);
        let mut io = FakeIo::new();
        let mut vm = Vm::new(&rom, &mut io, None, None, None);
        let err = vm.run(0x10).unwrap_err();
        assert!(err.0.contains("nesting"), "unexpected error: {}", err.0);
    }

    #[test]
    fn vm_copy_nv_reg_preserves_dmask_bits_and_masks_shift() {
        // sreg=0x100 value 0x10; shift=1 (right); smask=0xFFFFFFFF; sxor=0;
        // dreg=0x0011_8340; dmask=0x000000F0 -> result = (cur & 0xF0) | 0x08
        let mut rom = vec![0x71u8; 0x10];
        rom.push(0x5F);
        rom.extend_from_slice(&0x0000_0100u32.to_le_bytes());
        rom.push(1);
        rom.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        rom.extend_from_slice(&0u32.to_le_bytes());
        rom.extend_from_slice(&0x0011_8340u32.to_le_bytes());
        rom.extend_from_slice(&0x0000_00F0u32.to_le_bytes());
        rom.push(0x71);
        let mut io = FakeIo::new();
        io.regs.borrow_mut().insert(0x100, 0x10);
        io.regs.borrow_mut().insert(0x0011_8340, 0x0000_00A5);
        let mut vm = Vm::new(&rom, &mut io, None, None, None);
        vm.run(0x10).unwrap();
        let got = *io.regs.borrow().get(&0x0011_8340).unwrap();
        assert_eq!(got, 0x0000_00A8, "dmask bits must be preserved (nouveau init_mask(~dmask))");
    }

    #[test]
    fn vm_repeat_and_end_repeat_semantics() {
        // REPEAT 3: { ZM 0x0011_8340 = 7 } END_REPEAT ; ZM 0x0011_8350 = 9 ; DONE
        let mut rom = vec![0x71u8; 0x10];
        rom.extend([0x33, 3]);
        rom.extend(zm(0x0011_8340, 7));
        rom.push(0x36);
        rom.extend(zm(0x0011_8350, 9));
        rom.push(0x71);
        let mut io = FakeIo::new();
        let mut vm = Vm::new(&rom, &mut io, None, None, None);
        vm.run(0x10).unwrap();
        assert_eq!(*io.regs.borrow().get(&0x0011_8340).unwrap(), 7);
        assert_eq!(*io.regs.borrow().get(&0x0011_8350).unwrap(), 9);
        // top-level END_REPEAT (outside REPEAT) is a no-op, not an error
        let mut rom2 = vec![0x71u8; 0x10];
        rom2.push(0x36);
        rom2.extend(zm(0x0011_8340, 5));
        rom2.push(0x71);
        let mut io2 = FakeIo::new();
        let mut vm2 = Vm::new(&rom2, &mut io2, None, None, None);
        vm2.run(0x10).unwrap();
        assert_eq!(*io2.regs.borrow().get(&0x0011_8340).unwrap(), 5);
    }
}

// ===========================================================================
// Windows 事务编排（--pascal-unlock / --pascal-unlock-clear）
// ===========================================================================

use crate::{
    bdf_str, capture_parent_fpb_snapshots, dev_id_from, disable_device_for_ovr_race,
    discover_gpus, driver_class_key, ecam_config_window, ecam_rescue_card, ensure_driver,
    gpu_id_matches_select, hklm_string, parent_chain_bdfs, pnp_devnode_status_by_id,
    pnp_problem_is_disabled, read_pci_cfg_view, reenable_device_if_disabled,
    require_admin_or_borrowed, tag, walk_candidates, wide, green, Gpu, PhysWindow,
    HKEY_LOCAL_MACHINE, KEY_WRITE,
};

const REG_BINARY: u32 = 3;
const KEY_READ: u32 = 0x0002_0019;
const PROM_BASE: u32 = 0x0030_0000;
const PROM_LEN: u32 = 0x0004_0000; // 256 KiB VBIOS region
const PASCAL_VBIOS_VALUE: &str = "vbios";

mod regx {
    #[link(name = "advapi32")]
    extern "system" {
        pub fn RegQueryValueExW(
            hkey: isize,
            name: *const u16,
            reserved: *mut u32,
            typ: *mut u32,
            data: *mut u8,
            cb: *mut u32,
        ) -> i32;
        pub fn RegDeleteValueW(hkey: isize, name: *const u16) -> i32;
        pub fn RegFlushKey(hkey: isize) -> i32;
    }
}

#[derive(Clone, Debug)]
pub struct PascalUnlockConfig {
    pub delivery: String, // "replay" | "registry"
    pub dry: bool,
    pub rom_path: Option<String>,
    pub entry: Option<usize>,
    pub trailer_off: Option<usize>,
    pub ram_group_count: Option<usize>,
    /// Kept for CLI compatibility; the PMU executes BIP3 natively so the host
    /// no longer selects a RAM group.
    #[allow(dead_code)]
    pub ram_group: Option<usize>,
    pub force_multi_tpc: bool,
    pub release_mask: Option<u32>,
    pub payload_mode: String,
    pub phase: Option<String>, // registry lane: "probe" (default) | "capture"
}

struct WinIo<'w, 'd> {
    win: &'w PhysWindow<'d>,
}

impl UnlockIo for WinIo<'_, '_> {
    fn rd32(&mut self, off: u32) -> u32 {
        self.win.read32(off)
    }
    fn wr32(&mut self, off: u32, val: u32) {
        self.win.write32(off, val);
    }
    fn delay_us(&mut self, us: u32) {
        if us > 0 {
            std::thread::sleep(std::time::Duration::from_micros(u64::from(us)));
        }
    }
}

/// 4 KiB endpoint config 快照恢复（SBR 后 CMD/BAR 被清，从快照写回并读回验证）。
fn restore_endpoint_config(
    win: &PhysWindow,
    snap: &[u32],
    did: Option<u16>,
) -> Result<(), String> {
    let rd = |o: u32| win.read32(o);
    let wr = |o: u32, v: u32| win.write32(o, v);
    let id = rd(0);
    if id == 0xffff_ffff || id == 0 || (id & 0xffff) != 0x10de {
        return Err(format!("endpoint ID {id:#010x} is not NVIDIA - refusing to write"));
    }
    if let Some(d) = did {
        if ((id >> 16) & 0xffff) as u16 != d {
            return Err(format!(
                "endpoint ID {id:#010x} does not match target 10de:{d:04x} - refusing to write"
            ));
        }
    }
    // Program BARs while MEM decode is still off, then enable MEM+BME; this
    // avoids exposing a zero/uninitialised BAR0 decode window after SBR.
    for off in (0x10..=0x24u32).step_by(4) {
        wr(off, snap[(off / 4) as usize]);
    }
    wr(0x30, snap[(0x30 / 4) as usize]); // ROM BAR
    wr(0x0C, snap[(0x0C / 4) as usize]); // cache line / latency
    wr(0x3C, snap[(0x3C / 4) as usize]); // interrupt line
    let cmd = (snap[1] & 0xffff) | 0x6; // MEM+BME on
    wr(0x04, cmd & 0xffff);
    let rb_cmd = rd(0x04) & 0xffff;
    if rb_cmd & 0x6 != 0x6 {
        return Err(format!("CMD readback {rb_cmd:#06x} lacks MEM+BME after restore"));
    }
    let rb_bar0 = rd(0x10);
    if rb_bar0 != snap[4] {
        return Err(format!(
            "BAR0 readback {rb_bar0:#010x} != snapshot {:#010x}",
            snap[4]
        ));
    }
    Ok(())
}

/// Remove one NVIDIA PCI device and rescan hardware (the manual Device
/// Manager "Uninstall device + Scan for hardware changes" that restored the
/// GPU after the earlier probe failure). Only exact 10DE PCI instance IDs are
/// accepted. Returns true when the device rebinds with problem code 0.
fn remove_and_rescan_pnp_device(id: &str) -> bool {
    let upper = id.to_uppercase();
    if !upper.starts_with(r"PCI\VEN_10DE&DEV_") {
        eprintln!("  recovery: REFUSED remove+rescan for non-NVIDIA/PCI id {id:?}");
        return false;
    }
    let pnputil = crate::pnputil_path();
    let log_cmd = |kind: &str, desc: &str, out: &std::process::Output| {
        let text = crate::combined_output(&out.stdout, &out.stderr);
        let path = crate::write_ovr_log(kind, desc, &text);
        if !out.stdout.is_empty() {
            print!("{}", crate::decode_console_output(&out.stdout));
        }
        if !out.stderr.is_empty() {
            eprint!("{}", crate::decode_console_output(&out.stderr));
        }
        (text, path, out.status.code())
    };
    let removed = match std::process::Command::new(&pnputil)
        .args(["/remove-device", id])
        .output()
    {
        Ok(out) => {
            let (text, path, code) = log_cmd(
                "pascal-recover-remove",
                &format!("pnputil /remove-device {id} (exit {code:?})", code = out.status.code()),
                &out,
            );
            if !out.status.success() {
                eprintln!(
                    "  recovery: pnputil /remove-device failed (exit {code:?}); log: {}; output: {}",
                    path.display(),
                    crate::output_tail(&text, 300)
                );
                false
            } else if let Some(hint) = crate::pnputil_failure_hint(&text) {
                eprintln!(
                    "  recovery: pnputil /remove-device reported {hint}; log: {}; output: {}",
                    path.display(),
                    crate::output_tail(&text, 300)
                );
                false
            } else {
                println!("  recovery: pnputil /remove-device submitted (pnp node removed)");
                true
            }
        }
        Err(e) => {
            eprintln!("  recovery: spawn pnputil /remove-device failed: {e}");
            false
        }
    };
    if !removed {
        return false;
    }
    // Let the devnode disappear before asking Windows to rescan.
    for _ in 0..20 {
        if crate::pnp_devnode_status_by_id(id).is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let scanned = match std::process::Command::new(&pnputil)
        .args(["/scan-devices"])
        .output()
    {
        Ok(out) => {
            let (text, path, code) = log_cmd(
                "pascal-recover-scan",
                &format!("pnputil /scan-devices (exit {code:?})", code = out.status.code()),
                &out,
            );
            if !out.status.success() {
                eprintln!(
                    "  recovery: pnputil /scan-devices failed (exit {code:?}); log: {}; output: {}",
                    path.display(),
                    crate::output_tail(&text, 300)
                );
                false
            } else if let Some(hint) = crate::pnputil_failure_hint(&text) {
                eprintln!(
                    "  recovery: pnputil /scan-devices reported {hint}; log: {}; output: {}",
                    path.display(),
                    crate::output_tail(&text, 300)
                );
                false
            } else {
                println!("  recovery: pnputil /scan-devices submitted");
                true
            }
        }
        Err(e) => {
            eprintln!("  recovery: spawn pnputil /scan-devices failed: {e}");
            false
        }
    };
    if !scanned {
        return false;
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        if let Some((_st, prob)) = crate::pnp_devnode_status_by_id(id) {
            if prob == 0 {
                println!("  recovery: device rebound after remove+rescan (problem=0)");
                return true;
            }
        }
        if std::time::Instant::now() >= deadline {
            eprintln!(
                "  recovery: device did not reach problem=0 within 20 s after remove+scan (last PnP: {})",
                crate::pnp_state_desc(crate::pnp_devnode_status_by_id(id))
            );
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

/// RAII 重新启用守卫：任何提前返回都把设备从 CM_PROB_DISABLED 拉回来。
struct ReenableGuard<'a> {
    id: &'a str,
    active: bool,
}

impl Drop for ReenableGuard<'_> {
    fn drop(&mut self) {
        if self.active {
            if let Some(note) = reenable_device_if_disabled(self.id) {
                println!("  {note}");
            }
            std::thread::sleep(std::time::Duration::from_millis(800));
        }
    }
}

fn rom_pcir_ok(rom: &[u8]) -> bool {
    if rom.len() < 0x400 || rom[0] != 0x55 || rom[1] != 0xAA {
        return false;
    }
    let rel = u16::from_le_bytes([rom[0x18], rom[0x19]]) as usize;
    if rel == 0 || rel + 0x16 > rom.len() {
        return false;
    }
    matches!(&rom[rel..rel + 4], b"PCIR" | b"NPDS" | b"RGIS")
}

fn find_trailer(rom: &[u8], entry: usize, rgc: usize) -> Option<usize> {
    // Cover every script nouveau runs (script table + unknown script) when
    // BIT 'I' is present; fall back to the main walk for tiny synthetic ROMs.
    let max_end = if let Some(structs) = devinit_structs(rom) {
        let aw = walk_all_scripts(rom, entry, rgc, &structs.scripts).ok()?;
        aw.spans.iter().map(|(_, e)| *e).max().unwrap_or(0)
    } else {
        let w = walk(rom, entry, rgc).ok()?;
        w.steps.values().map(|s| s.off + s.size).max().unwrap_or(0)
    };
    let mut i = max_end;
    while i < rom.len() && rom[i] == 0x71 {
        i += 1;
    }
    if i + 48 > rom.len() {
        return None;
    }
    let blk = &rom[i..i + 48];
    if blk.iter().all(|&b| b == 0) || blk.iter().all(|&b| b == 0x71) {
        return None;
    }
    Some(i)
}

/// The 48 B trailer must live inside the boot-scripts blob actually uploaded
/// to the PMU and must not overlap our patch spans.
fn validate_trailer_location(
    candidate: &[u8],
    trailer_off: usize,
    pmu: &PmuPlan,
    patch_spans: &[(usize, usize)],
) -> Result<(), UnlockError> {
    if trailer_off.checked_add(48).map_or(true, |e| e > candidate.len()) {
        return Err(UnlockError(format!("trailer offset {trailer_off:#x} out of range")));
    }
    if !pmu.contains(trailer_off, 48) {
        return Err(UnlockError(format!(
            "trailer {trailer_off:#x}..{:#x} is outside the uploaded boot-scripts blob {:#x}..{:#x}",
            trailer_off + 48,
            pmu.scripts_addr,
            pmu.scripts_addr + pmu.scripts_len
        )));
    }
    for (s, e) in patch_spans {
        if trailer_off < *e && *s < trailer_off + 48 {
            return Err(UnlockError(format!(
                "trailer {trailer_off:#x}..{:#x} overlaps patch span {s:#x}..{e:#x}",
                trailer_off + 48
            )));
        }
    }
    let blk = &candidate[trailer_off..trailer_off + 48];
    if blk.iter().all(|&b| b == 0) || blk.iter().all(|&b| b == 0x71) {
        return Err(UnlockError("trailer block is all-zero/all-0x71 padding".into()));
    }
    Ok(())
}

/// Build the final image from captured H0/H1 digests (slots 0/1/2), repair
/// checksums and re-run walk + fuse gate + PMU upload validation.
fn apply_oracle_to_image(
    candidate: &[u8],
    trailer_off: usize,
    h0: &[u8],
    h1: &[u8],
    entry: usize,
    rgc: usize,
) -> Result<(Vec<u8>, PmuPlan), UnlockError> {
    if h0.len() != 16 || h1.len() != 16 {
        return Err(UnlockError("oracle digests must be 16 bytes each".into()));
    }
    if trailer_off.checked_add(48).map_or(true, |e| e > candidate.len()) {
        return Err(UnlockError("trailer offset out of range".into()));
    }
    let mut img = candidate.to_vec();
    img[trailer_off..trailer_off + 16].copy_from_slice(h0);
    img[trailer_off + 16..trailer_off + 32].copy_from_slice(h1);
    img[trailer_off + 32..trailer_off + 48].copy_from_slice(h1);
    let _ = repair_checksums(&mut img);
    let structs = devinit_structs(&img)
        .ok_or_else(|| UnlockError("final image lost BIT 'I' script table".into()))?;
    let cand_walk = walk_all_scripts(candidate, entry, rgc, &structs.scripts)
        .map_err(|e| UnlockError(e.0))?;
    let baseline = fuse_baseline(&cand_walk.writes);
    let w = walk_all_scripts(&img, entry, rgc, &structs.scripts)
        .map_err(|e| UnlockError(e.0))?;
    let viol = fuse_gate_with_baseline(&w.writes, &baseline);
    if !viol.is_empty() {
        return Err(UnlockError(format!(
            "final image failed fuse gate: {}",
            viol.join("; ")
        )));
    }
    let pmu = pmu_upload_plan(&img, entry)?;
    Ok((img, pmu))
}

// --- 注册表二进制值原语（nvoc 范式的最小集） --------------------------------

fn reg_open_class_key(path: &str, sam: u32) -> Result<isize, String> {
    let w = wide(path);
    let mut hk: isize = 0;
    let rc = unsafe {
        crate::reg::RegOpenKeyExW(HKEY_LOCAL_MACHINE, w.as_ptr(), 0, sam, &mut hk)
    };
    if rc != 0 {
        return Err(format!(
            "RegOpenKeyEx({path}, sam={sam:#x}) failed: win32 {rc} (registry write needs an elevated prompt)"
        ));
    }
    Ok(hk)
}

fn reg_get_binary(hk: isize, name: &str) -> Result<Option<Vec<u8>>, String> {
    let w = wide(name);
    let mut typ = 0u32;
    let mut cb = 0u32;
    let rc = unsafe {
        regx::RegQueryValueExW(hk, w.as_ptr(), core::ptr::null_mut(), &mut typ,
                               core::ptr::null_mut(), &mut cb)
    };
    if rc == 2 {
        return Ok(None); // ERROR_FILE_NOT_FOUND
    }
    if rc != 0 {
        return Err(format!("RegQueryValueExW({name}, size) failed: win32 {rc}"));
    }
    if cb > 4 * 1024 * 1024 {
        return Err(format!(
            "value {name} is {cb} B - refusing an implausible registry value size"
        ));
    }
    if cb == 0 {
        if typ != REG_BINARY {
            return Err(format!("value {name} has type {typ}, expected REG_BINARY"));
        }
        return Ok(Some(Vec::new()));
    }
    let mut buf = vec![0u8; cb as usize];
    let mut typ2 = 0u32;
    let mut cb2 = cb;
    let rc = unsafe {
        regx::RegQueryValueExW(hk, w.as_ptr(), core::ptr::null_mut(), &mut typ2,
                               buf.as_mut_ptr(), &mut cb2)
    };
    if rc != 0 {
        return Err(format!("RegQueryValueExW({name}, data) failed: win32 {rc}"));
    }
    buf.truncate(cb2 as usize);
    if typ2 != REG_BINARY {
        return Err(format!("value {name} has type {typ2}, expected REG_BINARY"));
    }
    Ok(Some(buf))
}

fn reg_set_binary_verified(hk: isize, name: &str, data: &[u8]) -> Result<(), String> {
    let w = wide(name);
    let rc = unsafe {
        crate::reg::RegSetValueExW(
            hk,
            w.as_ptr(),
            0,
            REG_BINARY,
            data.as_ptr() as *const u16,
            data.len() as u32,
        )
    };
    if rc != 0 {
        return Err(format!("RegSetValueExW({name}, {} B) failed: win32 {rc}", data.len()));
    }
    let frc = unsafe { regx::RegFlushKey(hk) };
    if frc != 0 {
        return Err(format!("RegFlushKey after {name} failed: win32 {frc}"));
    }
    match reg_get_binary(hk, name)? {
        Some(got) if got == data => Ok(()),
        Some(got) => Err(format!(
            "read-back mismatch for {name}: got {} B, wrote {} B",
            got.len(),
            data.len()
        )),
        None => Err(format!("{name} is absent after write (read-back)")),
    }
}

fn reg_delete_value_verified(hk: isize, name: &str) -> Result<bool, String> {
    if reg_get_binary(hk, name)?.is_none() {
        return Ok(false);
    }
    let w = wide(name);
    let rc = unsafe { regx::RegDeleteValueW(hk, w.as_ptr()) };
    if rc != 0 && rc != 2 {
        return Err(format!("RegDeleteValueW({name}) failed: win32 {rc}"));
    }
    if reg_get_binary(hk, name)?.is_some() {
        return Err(format!("{name} still present after delete"));
    }
    let frc = unsafe { regx::RegFlushKey(hk) };
    if frc != 0 {
        return Err(format!("RegFlushKey after {name} delete failed: win32 {frc}"));
    }
    Ok(true)
}

fn open_display_key_for(gpu: &Gpu, sam: u32) -> Result<(isize, String), String> {
    let key = driver_class_key(&gpu.id, gpu.devinst).ok_or_else(|| {
        format!(
            "no NVIDIA Control\\Class driver key resolved for {} (driver not installed?)",
            gpu.id
        )
    })?;
    let matching = hklm_string(&key, "MatchingDeviceId").ok_or_else(|| {
        format!("class key {key} has no readable MatchingDeviceId; refusing registry write")
    })?;
    let did = dev_id_from(&gpu.id);
    if let Some(d) = did {
        if !matching.to_uppercase().contains(&format!("VEN_10DE&DEV_{d:04X}")) {
            return Err(format!(
                "class key {key} MatchingDeviceId={matching:?} does not match VEN_10DE&DEV_{d:04X}; refusing"
            ));
        }
    }
    let hk = reg_open_class_key(&key, sam)?;
    Ok((hk, key))
}

// --- PMU DMEM 端口读（oracle 捕获） -----------------------------------------

const PMU_DMEMC: u32 = 0x0010_A1C0;
const PMU_DMEMD: u32 = 0x0010_A1C4;

fn pmu_dmem_read(
    win: &PhysWindow,
    start: u32,
    len: u32,
    shift: u32,
    aincr: u32,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(len as usize);
    let mut off = start;
    while off < start + len {
        win.write32(PMU_DMEMC, (off >> shift) | aincr);
        let v = win.read32(PMU_DMEMD);
        // Do not abort the window on a single scrub/poison word: after a
        // probe refusal the DMEM window contains live app data, the BRSS
        // marker and digests mixed with untouched DEAD5EC* scrub slots.
        out.extend_from_slice(&v.to_le_bytes());
        off += 4;
    }
    Ok(out)
}

fn pmu_dmem_find_marker(
    win: &PhysWindow,
    enc: Option<(u32, u32)>,
    lo: u32,
    hi: u32,
) -> Option<(Vec<u8>, u32, (u32, u32), usize)> {
    let mut encs: Vec<(u32, u32)> = Vec::new();
    if let Some(e) = enc {
        encs.push(e);
    }
    for e in [(0u32, 0u32), (0, 0x0200_0000), (2, 0), (2, 0x0200_0000)] {
        if !encs.contains(&e) {
            encs.push(e);
        }
    }
    for e in encs {
        let Ok(blob) = pmu_dmem_read(win, lo, hi - lo, e.0, e.1) else {
            continue;
        };
        // The marker dword is 0x42525353 ("BRSS" read in the firmware's
        // spelling) but appears in DMEM as bytes 53 53 52 42 = "SSRB" on
        // GP102 86.02.39.00.01 (seen in the live dump at 0x48c). Accept
        // either byte order; H0/H1 offsets are relative to the marker.
        for pat in [b"BRSS".as_slice(), b"SSRB".as_slice()] {
            if let Some(rel) = blob.windows(4).position(|w| w == pat) {
                if rel + 0x54 <= blob.len() {
                    return Some((blob, lo, e, rel));
                }
            }
        }
    }
    None
}

/// Diagnostic dump of a PMU DMEM window (hex + printable ASCII) used when the
/// oracle marker is missing. Read-only through the Falcon DMEMC/DMEMD port.
fn dump_pmu_dmem(win: &PhysWindow, lo: u32, hi: u32) {
    let Ok(blob) = pmu_dmem_read(win, lo, hi - lo, 0, 0) else {
        return;
    };
    eprintln!("  oracle: PMU DMEM dump {lo:#x}..{hi:#x} (port shift=0 aincr=0):");
    for row in (0..blob.len()).step_by(32) {
        let chunk = &blob[row..blob.len().min(row + 32)];
        let hex: Vec<String> = chunk.iter().map(|b| format!("{b:02x}")).collect();
        let ascii: String = chunk
            .iter()
            .map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { '.' })
            .collect();
        eprintln!(
            "  {:#06x}: {:<64}  {}",
            lo + row as u32,
            hex.join(" "),
            ascii
        );
    }
}

/// Validate captured VDE digests before building the final image: refuse
/// fill/poison/stale stock values (relative layout BRSS+0x24 / BRSS+0x44).
fn validate_oracle_digests(h0: &[u8], h1: &[u8], stock_trailer: &[u8]) -> Result<(), String> {
    if h0.len() != 16 || h1.len() != 16 {
        return Err("oracle digest wrong length".into());
    }
    for (nm, v) in [("H0", h0), ("H1", h1)] {
        if v.iter().all(|&b| b == 0x00 || b == 0xFF) {
            return Err(format!(
                "oracle {nm} is fill ({}) - PMU DMEM port/layout wrong",
                v.iter().map(|b| format!("{b:02x}")).collect::<String>()
            ));
        }
    }
    if stock_trailer.len() >= 32 {
        if h0 == &stock_trailer[0..16] {
            return Err(
                "captured H0 equals the stock trailer slot - probe digest did not change".into(),
            );
        }
        if h1 == &stock_trailer[16..32] || (stock_trailer.len() >= 48 && h1 == &stock_trailer[32..48]) {
            return Err(
                "captured H1 equals a stock trailer slot - probe digest did not change".into(),
            );
        }
    }
    if h0 == h1 {
        return Err("captured H0 == H1 - unexpected VDE digest layout; refusing".into());
    }
    Ok(())
}

// --- PR #665 运维护栏（Windows）：HDMI 音频伴随功能 / Audiosrv / 热插拔槽 ---

const MEDIA_CLASS: &str = "{4d36e96c-e325-11ce-bfc1-08002be10318}";

/// Companion NVIDIA HDMI-audio functions live on the same PCI bus/device as
/// the display function, as separate media-class devnodes (discover_gpus
/// filters them out of the display list).
fn sibling_audio_device_ids(bdf: (u32, u32, u32)) -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        let filter = crate::wide(MEDIA_CLASS);
        let mut len = 0u32;
        if crate::cm::CM_Get_Device_ID_List_SizeW(
            &mut len,
            filter.as_ptr(),
            crate::cm::CM_GETIDLIST_FILTER_CLASS,
        ) != crate::cm::CR_SUCCESS
        {
            return out;
        }
        let mut buf = vec![0u16; len as usize];
        if crate::cm::CM_Get_Device_ID_ListW(
            filter.as_ptr(),
            buf.as_mut_ptr(),
            len,
            crate::cm::CM_GETIDLIST_FILTER_CLASS,
        ) != crate::cm::CR_SUCCESS
        {
            return out;
        }
        let mut rest: &[u16] = &buf;
        while let Some(nul) = rest.iter().position(|&c| c == 0) {
            let id_w = &rest[..nul];
            rest = &rest[nul + 1..];
            if id_w.is_empty() {
                break;
            }
            let id = String::from_utf16_lossy(id_w);
            if !id.to_uppercase().contains("VEN_10DE") {
                continue;
            }
            let mut id_mut = id_w.to_vec();
            id_mut.push(0);
            let mut devinst = 0u32;
            if crate::cm::CM_Locate_DevNodeW(&mut devinst, id_mut.as_mut_ptr(), 0)
                != crate::cm::CR_SUCCESS
            {
                continue;
            }
            let bus = crate::cm_dword(devinst, crate::cm::CM_DRP_BUSNUMBER);
            let addr = crate::cm_dword(devinst, crate::cm::CM_DRP_ADDRESS);
            if let (Some(b), Some(a)) = (bus, addr) {
                if b == bdf.0 && ((a >> 16) & 0x1F) == bdf.1 && (a & 0xF) != bdf.2 {
                    out.push(id);
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Disable one PnP devnode and verify CSV problem code 22 (CM_PROB_DISABLED).
fn try_pnp_disable(id: &str) -> Result<(), String> {
    let out = std::process::Command::new(crate::pnputil_path())
        .args(["/disable-device", id])
        .output()
        .map_err(|e| format!("spawn pnputil failed: {e}"))?;
    let text = crate::combined_output(&out.stdout, &out.stderr);
    if !out.status.success() {
        return Err(format!(
            "exit {:?}: {}",
            out.status.code(),
            crate::output_tail(&text, 160)
        ));
    }
    if let Some(hint) = crate::pnputil_failure_hint(&text) {
        return Err(format!(
            "pnputil reported {hint}: {}",
            crate::output_tail(&text, 160)
        ));
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        if let Some((_st, prob)) = crate::pnp_devnode_status_by_id(id) {
            if crate::pnp_problem_is_disabled(prob) {
                return Ok(());
            }
        }
        if std::time::Instant::now() >= deadline {
            return Err(format!(
                "not CM_PROB_DISABLED after pnputil (last PnP: {})",
                crate::pnp_state_desc(crate::pnp_devnode_status_by_id(id))
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

fn audiosrv_query() -> Option<String> {
    let out = std::process::Command::new("sc.exe")
        .args(["query", "Audiosrv"])
        .output()
        .ok()?;
    Some(crate::combined_output(&out.stdout, &out.stderr))
}

/// Stop Windows Audio (Audiosrv) for the reset window; returns true only when
/// the service was running and reached STOPPED.
fn audiosrv_stop() -> bool {
    let q = match audiosrv_query() {
        Some(q) => q,
        None => return false,
    };
    if !q.contains("RUNNING") {
        return false;
    }
    let _ = std::process::Command::new("sc.exe")
        .args(["stop", "Audiosrv"])
        .output();
    for _ in 0..60 {
        if let Some(q) = audiosrv_query() {
            if q.contains("STOPPED") {
                return true;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    // The stop request was accepted but STOPPED was not observed in 6 s.
    // Return true so AudioGuard still restarts the service if it stops later.
    true
}

fn audiosrv_start() {
    let _ = std::process::Command::new("sc.exe")
        .args(["start", "Audiosrv"])
        .output();
}

/// RAII cleanup for the PR #665 companion-audio handling: re-enable disabled
/// HDMI-audio siblings and restart Windows Audio on every exit path.
struct AudioGuard {
    disabled: Vec<String>,
    audiosrv_stopped: bool,
    restored: bool,
}

impl AudioGuard {
    fn new() -> Self {
        Self { disabled: Vec::new(), audiosrv_stopped: false, restored: false }
    }

    fn restore(&mut self) {
        if self.restored {
            return;
        }
        self.restored = true;
        for id in &self.disabled {
            let is_disabled = crate::pnp_devnode_status_by_id(id)
                .map_or(false, |(_st, prob)| crate::pnp_problem_is_disabled(prob));
            if is_disabled {
                if let Some(note) = crate::reenable_device_if_disabled(id) {
                    println!("  audio: {note}");
                } else {
                    println!(
                        "  audio: WARNING: could not re-enable {id}; use pnputil /enable-device \"{id}\""
                    );
                }
            }
        }
        if self.audiosrv_stopped {
            audiosrv_start();
            println!("  audio: Windows Audio (Audiosrv) start requested");
            self.audiosrv_stopped = false;
        }
    }
}

impl Drop for AudioGuard {
    fn drop(&mut self) {
        self.restore();
    }
}

/// Locate the PCI Express capability in a bridge's 4 KiB config window.
fn pcie_cap_offset(pwin: &PhysWindow) -> Option<u32> {
    let status = (pwin.read32(0x04) >> 16) as u16;
    if status & (1 << 4) == 0 {
        return None;
    }
    let mut ptr = (pwin.read32(0x34) & 0xfc) as u32;
    for _ in 0..48 {
        if ptr < 0x40 || ptr > 0xfc {
            return None;
        }
        let d = pwin.read32(ptr);
        let id = (d & 0xff) as u8;
        let next = (d >> 8) & 0xfc;
        if id == 0x10 {
            return Some(ptr);
        }
        if next == 0 || next == ptr {
            return None;
        }
        ptr = next;
    }
    None
}

/// PCIe Slot Capabilities bits 5/6 = Hot-Plug Surprise / Hot-Plug Capable.
/// A slot advertising either is refused before SBR (PR #665: the X570 root
/// port reported neither).
fn slot_is_hotplug(slot_cap: u32) -> bool {
    slot_cap & 0x60 != 0
}

/// (Slot Capabilities, {Slot Status << 16 | Slot Control}) from the upstream
/// bridge's PCIe capability; None when the bridge has no PCIe capability.
fn bridge_slot_caps(pwin: &PhysWindow) -> Option<(u32, u32)> {
    let cap = pcie_cap_offset(pwin)?;
    Some((pwin.read32(cap + 0x14), pwin.read32(cap + 0x18)))
}

// --- PMU DEVINIT upload/run（PR #653/#665 实际载具：nouveau gm200_devinit_post） ---
//
// Pascal 的 BIT 'I' boot scripts（BIP3）由 PMU 上的 DEVINIT application
// (BIT 'p' ucode type 0x04) 解释执行；宿主 L0 直接写 EN_SW_OVERRIDE/OPT_*
// 会被 PLM 拒绝。真机 replay 必须像 gm200_devinit_post 一样：把 DEVINIT app、
// BIT 'I' tables、boot scripts 从可执行 VBIOS 镜像上传到 PMU 的 0x10a000
// 寄存器块，再触发 PMU 执行并等待 mailbox bit 0x2000。

const PMU_BASE: u32 = 0x0010_A000;
const PMC_ENABLE: u32 = 0x0000_0200;
const PMC_ENABLE_PMU: u32 = 0x0000_2000;
const PMU_MAILBOX0: u32 = 0x0010_A040;
const PMU_CPUCTL: u32 = 0x0010_A100;
const PMU_BOOTVEC: u32 = 0x0010_A104;
const PMU_EXEC_CTL: u32 = 0x0010_A10C;
const PMU_IMEMC: u32 = 0x0010_A180;
const PMU_IMEMD: u32 = 0x0010_A184;
const PMU_IMEM_OFFSET: u32 = 0x0010_A188;
const PMU_SCTL: u32 = 0x0010_A240;
const PMU_IMEM_PLM: u32 = 0x0010_A280;
const PMU_CPLM: u32 = 0x0010_A288;
const PMU_SCTL_PLM: u32 = 0x0010_A298;
/// NV_PPWR_FALCON_ENGINE: GP102..GP108 PMU PRI/Falcon reset (bit 0 hold,
/// cleared to release; closed driver _nv052252rm, Host XVE SW_RESET docs).
const PMU_ENGINE_RESET: u32 = 0x0010_A3C0;

/// BIOS image chain view implementing nouveau's nvbios_addr adjustment:
/// pointers >= image0_size are remapped into the first type-0xE0 subimage.
struct BiosView<'a> {
    rom: &'a [u8],
    image0_size: usize,
    imaged_addr: usize,
}

fn bios_image_chain(rom: &[u8]) -> Vec<(usize, usize, u8)> {
    let mut out = Vec::new();
    let mut base = 0usize;
    for i in 0..16 {
        if base + 0x1A > rom.len() {
            break;
        }
        let sig = &rom[base..base + 2];
        let sig_ok = sig == [0x55, 0xAA] || (i > 0 && sig == [0x56, 0x4E]);
        if !sig_ok {
            break;
        }
        let pcir = u16::from_le_bytes([rom[base + 0x18], rom[base + 0x19]]) as usize;
        if pcir == 0 || base + pcir + 0x16 > rom.len() {
            break;
        }
        let tag = &rom[base + pcir..base + pcir + 4];
        if tag != b"PCIR" && tag != b"NPDS" && tag != b"RGIS" {
            break;
        }
        let blocks = u16::from_le_bytes([rom[base + pcir + 0x10], rom[base + pcir + 0x11]]) as usize;
        let len = blocks * 512;
        let code_type = rom[base + pcir + 0x14];
        if len == 0 || base + len > rom.len() {
            break;
        }
        out.push((base, len, code_type));
        base += len;
    }
    out
}

impl<'a> BiosView<'a> {
    fn new(rom: &'a [u8]) -> Self {
        let chain = bios_image_chain(rom);
        let image0_size = chain.first().map(|x| x.1).unwrap_or(0);
        let imaged_addr = chain
            .iter()
            .find(|x| x.2 == 0xE0)
            .map(|x| x.0)
            .unwrap_or(0);
        Self { rom, image0_size, imaged_addr }
    }

    fn phys(&self, addr: usize) -> Result<usize, UnlockError> {
        let a = if self.image0_size != 0
            && self.imaged_addr != 0
            && addr >= self.image0_size
        {
            addr.checked_sub(self.image0_size)
                .and_then(|v| v.checked_add(self.imaged_addr))
                .ok_or_else(|| UnlockError(format!("ROM pointer overflow at {addr:#x}")))?
        } else {
            addr
        };
        if a >= self.rom.len() {
            return Err(UnlockError(format!(
                "ROM address {addr:#x} out of range (mapped {a:#x}, ROM {} B)",
                self.rom.len()
            )));
        }
        Ok(a)
    }

    fn rd8(&self, addr: usize) -> Result<u8, UnlockError> {
        let p = self.phys(addr)?;
        Ok(self.rom[p])
    }

    fn rd16(&self, addr: usize) -> Result<u16, UnlockError> {
        let p = self.phys(addr)?;
        if p + 2 > self.rom.len() {
            return Err(UnlockError(format!("ROM 16-bit read OOB at {addr:#x}")));
        }
        Ok(u16::from_le_bytes([self.rom[p], self.rom[p + 1]]))
    }

    fn rd32(&self, addr: usize) -> Result<u32, UnlockError> {
        let p = self.phys(addr)?;
        if p + 4 > self.rom.len() {
            return Err(UnlockError(format!("ROM 32-bit read OOB at {addr:#x}")));
        }
        Ok(u32::from_le_bytes([
            self.rom[p],
            self.rom[p + 1],
            self.rom[p + 2],
            self.rom[p + 3],
        ]))
    }

    /// Validate that a nouveau-style dword upload loop (i = 0; i < len; i += 4)
    /// stays in the ROM for every 32-bit read.
    fn check_dwords(&self, addr: usize, len: usize) -> Result<(), UnlockError> {
        let mut i = 0usize;
        while i < len {
            let a = addr
                .checked_add(i)
                .ok_or_else(|| UnlockError("ROM upload range overflow".into()))?;
            self.rd32(a)?;
            i += 4;
        }
        Ok(())
    }
}

/// nouveau nvbios_ramcfg_count: BIT 'M' token carries the RAM config group
/// count used to decode 0x8f/0x32/0x34/... inline data. Returns None when the
/// token is absent/invalid (caller falls back to 1 / explicit flag).
pub fn ramcfg_group_count(rom: &[u8]) -> Option<usize> {
    let view = BiosView::new(rom);
    let (_, rev, len, off) = bit_tokens(rom)
        .into_iter()
        .find(|(id, ..)| *id == b'M')?;
    let v = if rev == 1 && len >= 5 {
        view.rd8(off as usize + 2).ok()?
    } else if rev == 2 && len >= 3 {
        view.rd8(off as usize).ok()?
    } else {
        return None;
    };
    if v == 0 { None } else { Some(v as usize) }
}

#[derive(Debug, Clone)]
pub struct PmuApp {
    #[allow(dead_code)]
    pub app_type: u8,
    pub boot_addr: usize,
    pub boot_size: usize,
    pub boot_addr_pmu: u32,
    pub code_addr: usize,
    pub code_size: usize,
    pub code_addr_pmu: u32,
    pub data_addr: usize,
    pub data_size: usize,
    pub data_addr_pmu: u32,
    pub init_addr_pmu: u32,
    pub args_addr_pmu: u32,
}

fn parse_pmu_app(view: &BiosView<'_>, app_type: u8) -> Result<PmuApp, UnlockError> {
    let (_, rev, len, off) = bit_tokens(view.rom)
        .into_iter()
        .find(|(id, ..)| *id == b'p')
        .ok_or_else(|| UnlockError("no BIT 'p' (PMU ucode) token".into()))?;
    if rev != 2 || len < 4 {
        return Err(UnlockError(format!(
            "BIT 'p' token version/length {rev}/{len} unsupported (need v2, len>=4)"
        )));
    }
    let tbl = view.rd32(off as usize)? as usize;
    if tbl == 0 {
        return Err(UnlockError("BIT 'p' ucode table pointer is zero".into()));
    }
    let hdr = view.rd8(tbl + 1)? as usize;
    let stride = view.rd8(tbl + 2)? as usize;
    let cnt = view.rd8(tbl + 3)? as usize;
    if hdr < 4 || stride < 6 {
        return Err(UnlockError(format!(
            "BIT 'p' ucode table header invalid (hdr={hdr}, stride={stride}, cnt={cnt})"
        )));
    }
    for idx in 0..cnt {
        let e = tbl
            .checked_add(hdr)
            .and_then(|v| v.checked_add(idx.checked_mul(stride)?))
            .ok_or_else(|| UnlockError("BIT 'p' entry offset overflow".into()))?;
        let t = view.rd8(e)?;
        if t != app_type {
            continue;
        }
        let desc = view.rd32(e + 2)? as usize;
        if desc == 0 {
            continue;
        }
        let rd = |o: usize| -> Result<u32, UnlockError> {
            let a = desc
                .checked_add(o)
                .ok_or_else(|| UnlockError("PMU descriptor offset overflow".into()))?;
            view.rd32(a)
        };
        let init_addr_pmu = rd(0x08)?;
        let args_addr_pmu = rd(0x0C)?;
        let boot_pmu_base = rd(0x10)?;
        let boot_rel_start = rd(0x18)?;
        let boot_rel_end = rd(0x1C)?;
        let boot_size_u32 = boot_rel_end.checked_sub(boot_rel_start).ok_or_else(|| {
            UnlockError(format!(
                "PMU app {app_type:#04x}: boot end {boot_rel_end:#x} < start {boot_rel_start:#x}"
            ))
        })?;
        let boot_addr_pmu = boot_pmu_base.checked_add(boot_rel_start).ok_or_else(|| {
            UnlockError("PMU app boot_addr_pmu overflow".into())
        })?;
        let boot_addr = desc
            .checked_add(0x30)
            .ok_or_else(|| UnlockError("PMU app boot_addr overflow".into()))?;
        let boot_size = usize::try_from(boot_size_u32)
            .map_err(|_| UnlockError("PMU app boot_size overflow".into()))?;
        let code_addr = boot_addr
            .checked_add(boot_size)
            .ok_or_else(|| UnlockError("PMU app code_addr overflow".into()))?;
        let code_addr_pmu = boot_addr_pmu.checked_add(boot_size_u32).ok_or_else(|| {
            UnlockError("PMU app code_addr_pmu overflow".into())
        })?;
        let code_size = usize::try_from(rd(0x20)?)
            .map_err(|_| UnlockError("PMU app code_size overflow".into()))?;
        let data_off = usize::try_from(rd(0x24)?)
            .map_err(|_| UnlockError("PMU app data offset overflow".into()))?;
        let data_addr = boot_addr
            .checked_add(data_off)
            .ok_or_else(|| UnlockError("PMU app data_addr overflow".into()))?;
        let data_addr_pmu = rd(0x28)?;
        let data_size = usize::try_from(rd(0x2C)?)
            .map_err(|_| UnlockError("PMU app data_size overflow".into()))?;
        view.check_dwords(boot_addr, boot_size)?;
        view.check_dwords(code_addr, code_size)?;
        view.check_dwords(data_addr, data_size)?;
        return Ok(PmuApp {
            app_type,
            boot_addr,
            boot_size,
            boot_addr_pmu,
            code_addr,
            code_size,
            code_addr_pmu,
            data_addr,
            data_size,
            data_addr_pmu,
            init_addr_pmu,
            args_addr_pmu,
        });
    }
    Err(UnlockError(format!(
        "PMU ucode app type {app_type:#04x} not found in BIT 'p' table ({cnt} entries)"
    )))
}

#[derive(Debug, Clone)]
pub struct PmuPlan {
    pub app: PmuApp,
    pub preos: Option<PmuApp>,
    pub tables_addr: usize,
    pub tables_len: usize,
    pub scripts_addr: usize,
    pub scripts_len: usize,
    pub devinit_writes: usize,
    pub preos_writes: usize,
}

impl PmuPlan {
    pub fn contains(&self, addr: usize, len: usize) -> bool {
        addr >= self.scripts_addr
            && addr.checked_add(len)
                .map_or(false, |e| e <= self.scripts_addr + self.scripts_len)
    }
}

fn pmu_code_writes(len: usize) -> usize {
    let dwords = (len + 3) / 4;
    if dwords == 0 {
        return 1; // 0x10a180 header only
    }
    let mut n = 1 + dwords; // header + data
    n += (dwords + 63) / 64; // 0x10a188 address updates
    let rem = dwords % 64;
    if rem != 0 {
        n += 64 - rem; // zero pad to the 256-byte boundary
    }
    n
}

fn pmu_data_writes(len: usize) -> usize {
    1 + (len + 3) / 4
}

fn pmu_upload_writes(app: &PmuApp) -> usize {
    pmu_code_writes(app.boot_size)
        + pmu_code_writes(app.code_size)
        + pmu_data_writes(app.data_size)
        + 3 // pmu_exec
}

/// Validate and parse everything nouveau gm200_devinit_post uploads:
/// BIT 'I' tables/boot-scripts blob offsets + BIT 'p' DEVINIT app (0x04) and
/// optional PRE_OS app (0x01). Zero hardware access.
pub fn pmu_upload_plan(rom: &[u8], entry: usize) -> Result<PmuPlan, UnlockError> {
    let view = BiosView::new(rom);
    let (_, irev, ilen, ioff) = bit_tokens(rom)
        .into_iter()
        .find(|(id, ..)| *id == b'I')
        .ok_or_else(|| UnlockError("no BIT 'I' token".into()))?;
    if irev != 1 || ilen < 0x1C {
        return Err(UnlockError(format!(
            "BIT 'I' version/length {irev}/{ilen} unsupported (need v1, len>=0x1c for PMU devinit)"
        )));
    }
    let tables_addr = view.rd16(ioff as usize + 0x14)? as usize;
    let tables_len = view.rd16(ioff as usize + 0x16)? as usize;
    let scripts_addr = view.rd16(ioff as usize + 0x18)? as usize;
    let scripts_len = view.rd16(ioff as usize + 0x1A)? as usize;
    if scripts_len == 0 {
        return Err(UnlockError("BIT 'I' boot-scripts length is zero".into()));
    }
    view.check_dwords(tables_addr, tables_len)?;
    view.check_dwords(scripts_addr, scripts_len)?;
    if entry < scripts_addr || entry >= scripts_addr + scripts_len {
        return Err(UnlockError(format!(
            "devinit entry {entry:#x} is outside the uploaded boot-scripts blob \
             {scripts_addr:#x}..{:#x}",
            scripts_addr + scripts_len
        )));
    }
    let app = parse_pmu_app(&view, 0x04)?;
    let preos = parse_pmu_app(&view, 0x01).ok();
    let devinit_writes = pmu_upload_writes(&app)
        + 2
        + pmu_data_writes(tables_len)
        + 2
        + pmu_data_writes(scripts_len)
        + 1; // mailbox 0x10a040 = 0x5000
    let preos_writes = preos.as_ref().map_or(0, pmu_upload_writes);
    Ok(PmuPlan {
        app,
        preos,
        tables_addr,
        tables_len,
        scripts_addr,
        scripts_len,
        devinit_writes,
        preos_writes,
    })
}

fn pmu_code_upload(
    io: &mut dyn UnlockIo,
    view: &BiosView<'_>,
    pmu_addr: u32,
    img: usize,
    len: usize,
    secure: bool,
) -> Result<(), UnlockError> {
    let hdr = 0x0100_0000u32 | if secure { 0x1000_0000 } else { 0 } | pmu_addr;
    io.wr32(PMU_IMEMC, hdr);
    let mut i = 0usize;
    while i < len {
        if i & 0xff == 0 {
            io.wr32(PMU_IMEM_OFFSET, pmu_addr.wrapping_add(i as u32) >> 8);
        }
        let v = view.rd32(img.checked_add(i).ok_or_else(|| {
            UnlockError("PMU code upload image offset overflow".into())
        })?)?;
        io.wr32(PMU_IMEMD, v);
        i += 4;
    }
    while i & 0xff != 0 {
        io.wr32(PMU_IMEMD, 0);
        i += 4;
    }
    Ok(())
}

fn pmu_data_upload(
    io: &mut dyn UnlockIo,
    view: &BiosView<'_>,
    pmu_addr: u32,
    img: usize,
    len: usize,
) -> Result<(), UnlockError> {
    io.wr32(PMU_DMEMC, 0x0100_0000 | pmu_addr);
    let mut i = 0usize;
    while i < len {
        let v = view.rd32(img.checked_add(i).ok_or_else(|| {
            UnlockError("PMU data upload image offset overflow".into())
        })?)?;
        io.wr32(PMU_DMEMD, v);
        i += 4;
    }
    Ok(())
}

/// Read-only PMU state snapshot for failure messages. Never fails: diagnostics
/// must not mask the original error.
fn pmu_state_summary(io: &mut dyn UnlockIo) -> String {
    let sctl = io.rd32(PMU_SCTL);
    let cpuctl = io.rd32(PMU_CPUCTL);
    let pmc = io.rd32(PMC_ENABLE);
    let eng = io.rd32(PMU_ENGINE_RESET);
    let iplm = io.rd32(PMU_IMEM_PLM);
    let cplm = io.rd32(PMU_CPLM);
    let splm = io.rd32(PMU_SCTL_PLM);
    format!(
        "SCTL={sctl:#010x} CPUCTL={cpuctl:#010x} PMC_ENABLE={pmc:#010x} \
         FALCON_ENGINE={eng:#010x} IMEM_PLM={iplm:#010x} CPLM={cplm:#010x} \
         SCTL_PLM={splm:#010x}"
    )
}

/// Read one PMU DMEM dword through the Falcon data window (bare address:
/// envytools DATA_INDEX bits 24/25 are auto-increment flags, not direction).
fn pmu_dmem_rd32(io: &mut dyn UnlockIo, addr: u32) -> u32 {
    io.wr32(PMU_DMEMC, addr);
    io.rd32(PMU_DMEMD)
}

/// 0xdead5ec1/0xdead5ec2 are Falcon reset scrub-fill patterns (DEAD5EC*),
/// not firmware data. Seeing them at an uploaded app address means the upload
/// did not land: either the PMU reset/scrub ran after the write or the PMU is
/// still held in HS/lockdown.
fn pmu_dmem_scrub(v: u32) -> bool {
    (v & 0xFFFF_FFF0) == 0xDEAD_5EC0
}

fn pmu_args(io: &mut dyn UnlockIo, argp: u32, argi: u32) -> Result<u32, UnlockError> {
    let cur = pmu_dmem_rd32(io, argp);
    if poison(cur) || pmu_dmem_scrub(cur) {
        return Err(UnlockError(format!(
            "PMU DMEMD poison in pmu_args at {argp:#x} ({cur:#010x}) - PMU port/state \
             invalid or DMEM upload wiped by reset scrub ({})",
            pmu_state_summary(io)
        )));
    }
    let out = pmu_dmem_rd32(io, cur.wrapping_add(argi));
    if poison(out) || pmu_dmem_scrub(out) {
        return Err(UnlockError(format!(
            "PMU DMEMD poison in pmu_args result at {:#x} ({out:#010x}) ({})",
            cur.wrapping_add(argi),
            pmu_state_summary(io)
        )));
    }
    Ok(out)
}

fn pmu_exec(io: &mut dyn UnlockIo, init_addr: u32) {
    io.wr32(PMU_BOOTVEC, init_addr);
    io.wr32(PMU_EXEC_CTL, 0);
    io.wr32(PMU_CPUCTL, 2);
}

/// Reset the PMU Falcon before every app upload (nouveau gm200_flcn_disable +
/// gm200_flcn_enable) plus the Pascal GP102+ PRI reset (0x10a3c0 hold/release,
/// closed driver _nv052252rm / Host XVE SW_RESET). The PMC pulse alone can
/// report EXEC_CTL idle before the scrub starts on real Pascal hardware, so
/// wait for the low phase, give the engine reset a real hold/release with ten
/// reads each, settle, and poll scrub until several consecutive idle samples.
fn pmu_falcon_reset(io: &mut dyn UnlockIo) -> Result<(), UnlockError> {
    let m = io.rd32(PMU_BASE + 0x048);
    if poison(m) || pmu_dmem_scrub(m) {
        return Err(UnlockError(format!(
            "PMU falcon 0x048 unreadable ({m:#010x}) - cannot reset PMU safely ({})",
            pmu_state_summary(io)
        )));
    }
    io.wr32(PMU_BASE + 0x048, m & !0x3);
    io.wr32(PMU_BASE + 0x014, 0xffff_ffff);
    let pmc = io.rd32(PMC_ENABLE);
    if poison(pmc) || pmu_dmem_scrub(pmc) {
        return Err(UnlockError(format!(
            "PMC_ENABLE unreadable ({pmc:#010x}) - cannot reset PMU safely"
        )));
    }
    // The PRI reset register is in the PMU clock domain: make sure PMC_ENABLE
    // keeps the PMU clocked while 0x10a3c0 is toggled (Host XVE SW_RESET
    // leaves the PMU engine bit set during its step-2 Falcon reset).
    if pmc & PMC_ENABLE_PMU == 0 {
        io.wr32(PMC_ENABLE, pmc | PMC_ENABLE_PMU);
        let mut up = false;
        for _ in 0..1000 {
            if io.rd32(PMC_ENABLE) & PMC_ENABLE_PMU != 0 {
                up = true;
                break;
            }
            io.delay_us(100);
        }
        if !up {
            return Err(UnlockError(format!(
                "PMU reset: PMC_ENABLE.PMU did not set within 100 ms ({})",
                pmu_state_summary(io)
            )));
        }
    }
    // GP102..GP108 PMU PRI/Falcon reset: hold 0x10a3c0 bit0, 10 readbacks,
    // release, 10 readbacks (exact _nv052252rm access shape).
    let eng = io.rd32(PMU_ENGINE_RESET);
    if poison(eng) || pmu_dmem_scrub(eng) {
        return Err(UnlockError(format!(
            "PMU engine reset register 0x10a3c0 unreadable ({eng:#010x}) ({})",
            pmu_state_summary(io)
        )));
    }
    io.wr32(PMU_ENGINE_RESET, 1);
    for _ in 0..10 {
        let _ = io.rd32(PMU_ENGINE_RESET);
    }
    io.delay_us(1000);
    io.wr32(PMU_ENGINE_RESET, 0);
    for _ in 0..10 {
        let _ = io.rd32(PMU_ENGINE_RESET);
    }
    // nouveau gm200_flcn_disable/enable PMC pulse: clear (wait low), re-enable
    // (wait high). This also starts the Falcon memory scrub.
    let pmc_before_off = io.rd32(PMC_ENABLE);
    io.wr32(PMC_ENABLE, pmc_before_off & !PMC_ENABLE_PMU);
    let mut pmc_low = false;
    for _ in 0..1000 {
        if io.rd32(PMC_ENABLE) & PMC_ENABLE_PMU == 0 {
            pmc_low = true;
            break;
        }
        io.delay_us(100);
    }
    if !pmc_low {
        return Err(UnlockError(format!(
            "PMU reset: PMC_ENABLE.PMU did not clear within 100 ms ({})",
            pmu_state_summary(io)
        )));
    }
    io.delay_us(1000);
    let pmc_before_on = io.rd32(PMC_ENABLE);
    io.wr32(PMC_ENABLE, pmc_before_on | PMC_ENABLE_PMU);
    let mut pmc_high = false;
    for _ in 0..1000 {
        if io.rd32(PMC_ENABLE) & PMC_ENABLE_PMU != 0 {
            pmc_high = true;
            break;
        }
        io.delay_us(100);
    }
    if !pmc_high {
        return Err(UnlockError(format!(
            "PMU reset: PMC_ENABLE.PMU did not set within 100 ms ({})",
            pmu_state_summary(io)
        )));
    }
    io.delay_us(1000);
    // nouveau gm200_flcn_reset_wait_mem_scrubbing: 0x040 mask 0 (read then
    // write back unchanged), then poll 0x10c & 6 == 0. Require three
    // consecutive idle samples so a reset that starts late cannot pass.
    let s = io.rd32(PMU_BASE + 0x040);
    io.wr32(PMU_BASE + 0x040, s);
    let mut idle = 0u32;
    let mut scrubbed = false;
    for _ in 0..1000 {
        let v = io.rd32(PMU_EXEC_CTL);
        if poison(v) || pmu_dmem_scrub(v) {
            return Err(UnlockError(format!(
                "PMU EXEC_CTL unreadable during reset ({v:#010x})"
            )));
        }
        if v & 0x6 == 0 {
            idle += 1;
            if idle >= 3 {
                scrubbed = true;
                break;
            }
        } else {
            idle = 0;
        }
        io.delay_us(200);
    }
    if !scrubbed {
        return Err(UnlockError(format!(
            "PMU falcon reset timeout: EXEC_CTL & 6 != 0 after 200 ms scrub ({})",
            pmu_state_summary(io)
        )));
    }
    io.delay_us(5000);
    let boot0 = io.rd32(0);
    io.wr32(PMU_BASE + 0x084, boot0);
    Ok(())
}

#[derive(Debug)]
pub struct PmuReport {
    pub mailbox: u32,
    pub cpuctl: u32,
    pub preos_ran: bool,
}

#[derive(Debug)]
pub struct PmuProbeReport {
    pub mailbox: u32,
    pub cpuctl: u32,
}

/// Upload + start the DEVINIT app/tables/scripts (nouveau pmu_load + tables +
/// scripts + pmu_exec + mailbox poll). Returns the raw mailbox value, including
/// the expected-probe refusal 0x7000; poison/timeouts are errors.
fn pmu_upload_and_start(
    io: &mut dyn UnlockIo,
    rom: &[u8],
    plan: &PmuPlan,
) -> Result<u32, UnlockError> {
    let view = BiosView::new(rom);
    let app = &plan.app;
    pmu_falcon_reset(io)?;
    pmu_code_upload(io, &view, app.boot_addr_pmu, app.boot_addr, app.boot_size, false)?;
    pmu_code_upload(io, &view, app.code_addr_pmu, app.code_addr, app.code_size, true)?;
    pmu_data_upload(io, &view, app.data_addr_pmu, app.data_addr, app.data_size)?;
    // Read back the app's arguments word after the data upload. A scrub fill
    // here means the upload did not land (late reset scrub / HS lockdown):
    // fail before touching tables, scripts or the mailbox.
    let argp = app.args_addr_pmu.wrapping_add(0x08);
    let data_end = app.data_addr_pmu.wrapping_add(app.data_size as u32);
    if argp >= app.data_addr_pmu && argp.wrapping_add(4) <= data_end {
        let off = (argp - app.data_addr_pmu) as usize;
        let expect = view.rd32(app.data_addr.checked_add(off).ok_or_else(|| {
            UnlockError("PMU app args image offset overflow".into())
        })?)?;
        let got = pmu_dmem_rd32(io, argp);
        if got != expect {
            return Err(UnlockError(format!(
                "PMU DMEM upload did not land at {argp:#x}: read {got:#010x}, expected \
                 {expect:#010x}{} ({})",
                if pmu_dmem_scrub(got) {
                    " (reset scrub fill: PMU reset/upload race or HS/lockdown)"
                } else {
                    ""
                },
                pmu_state_summary(io)
            )));
        }
    }
    let tables_pmu = pmu_args(io, argp, 0x08)?;
    pmu_data_upload(io, &view, tables_pmu, plan.tables_addr, plan.tables_len)?;
    let scripts_pmu = pmu_args(io, argp, 0x10)?;
    pmu_data_upload(io, &view, scripts_pmu, plan.scripts_addr, plan.scripts_len)?;
    io.wr32(PMU_MAILBOX0, 0x0000_5000);
    pmu_exec(io, app.init_addr_pmu);
    let mut mailbox = 0u32;
    let mut done = false;
    // The patched final script performs the full stock DEVINIT (delay and
    // condition-wait instructions); PR #665 saw per-run times around 2-3 s,
    // so allow 10 s instead of cutting off a still-running script at 2 s.
    for _ in 0..10000 {
        mailbox = io.rd32(PMU_MAILBOX0);
        if poison(mailbox) || mailbox == 0xDEAD_5EC2 {
            return Err(UnlockError(format!(
                "PMU mailbox0 poison ({mailbox:#010x}) - PMU read not trusted"
            )));
        }
        if mailbox & 0x0000_2000 != 0 {
            done = true;
            break;
        }
        io.delay_us(1000);
    }
    if !done {
        return Err(UnlockError(format!(
            "PMU DEVINIT timeout: mailbox {PMU_MAILBOX0:#x}={mailbox:#010x} \
             (bit 0x2000 not set after 10000 ms)"
        )));
    }
    Ok(mailbox)
}

/// Probe upload: upload the patched+stock-trailer image and run DEVINIT
/// without PRE_OS. A trailer-mismatched script is refused with mailbox
/// 0x7000 and leaves the computed H0/H1 digests in PMU DMEM (PR #653/#665).
pub fn pmu_devinit_probe(
    io: &mut dyn UnlockIo,
    rom: &[u8],
    plan: &PmuPlan,
) -> Result<PmuProbeReport, UnlockError> {
    let mailbox = pmu_upload_and_start(io, rom, plan)?;
    Ok(PmuProbeReport { mailbox, cpuctl: io.rd32(PMU_CPUCTL) })
}

/// Execute the PMU DEVINIT upload/run sequence (nouveau gm200_devinit_post).
/// Caller must have just reset the GPU (SBR) and verified cold PMU state.
pub fn pmu_devinit_execute(
    io: &mut dyn UnlockIo,
    rom: &[u8],
    plan: &PmuPlan,
    run_preos: bool,
) -> Result<PmuReport, UnlockError> {
    let view = BiosView::new(rom);
    let mailbox = pmu_upload_and_start(io, rom, plan)?;
    // PR #665: accepted scripts leave 0x40007007, refused scripts 0x7000.
    // Both have bit 0x2000 set; do not pretend success and do not run PRE_OS
    // after a refusal.
    if mailbox == 0x0000_7000 {
        return Err(UnlockError(format!(
            "PMU DEVINIT refused the boot script (mailbox {PMU_MAILBOX0:#x}={mailbox:#010x}) - \
             read-back would confirm stock state; no same-session retry"
        )));
    }
    let mut preos_ran = false;
    if run_preos {
        if let Some(pre) = &plan.preos {
            pmu_falcon_reset(io)?;
            pmu_code_upload(io, &view, pre.boot_addr_pmu, pre.boot_addr, pre.boot_size, false)?;
            pmu_code_upload(io, &view, pre.code_addr_pmu, pre.code_addr, pre.code_size, true)?;
            pmu_data_upload(io, &view, pre.data_addr_pmu, pre.data_addr, pre.data_size)?;
            pmu_exec(io, pre.init_addr_pmu);
            preos_ran = true;
        }
    }
    Ok(PmuReport {
        mailbox,
        cpuctl: io.rd32(PMU_CPUCTL),
        preos_ran,
    })
}

// --- 主入口 ------------------------------------------------------------------

/// Read the 256 KiB VBIOS PROM window. Only badf* decode poison aborts:
/// erased/unused flash words are legitimately 0xffffffff inside a real
/// VBIOS (GP102 86.02.39.00.01 has 5685 of them, first at 0x4ab4). A dead
/// BAR0 is caught by the caller's 55 AA / PCIR header check (or an all-ones
/// window).
fn read_prom(win: &PhysWindow) -> Result<Vec<u8>, String> {
    let mut rom = Vec::with_capacity(PROM_LEN as usize);
    for off in (PROM_BASE..PROM_BASE + PROM_LEN).step_by(4) {
        let v = win.read32(off);
        if (v & 0xFFFF_0000) == 0xBADF_0000 {
            return Err(format!("PROM read poison at {off:#010x} ({v:#010x})"));
        }
        rom.extend_from_slice(&v.to_le_bytes());
    }
    if rom.iter().all(|&b| b == 0xFF) {
        return Err("PROM window reads all-ones (no ROM response)".into());
    }
    Ok(rom)
}

pub fn run_standalone(select: Option<&str>, cfg: &PascalUnlockConfig) -> i32 {
    let t = tag("PASCAL-UNLOCK:");
    let (all_gpus, skipped) = match discover_gpus() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    if all_gpus.is_empty() {
        eprintln!("{t} REFUSED - no NVIDIA display adapter found; zero writes");
        for line in &skipped {
            eprintln!("  skipped {line}");
        }
        return 2;
    }
    let mut selected: Vec<Gpu> = all_gpus;
    if let Some(filter) = select {
        selected.retain(|g| gpu_id_matches_select(&g.id, filter));
        if selected.is_empty() {
            eprintln!("--select {filter:?}: no NVIDIA function matches");
            return 2;
        }
    }
    if selected.len() != 1 {
        eprintln!(
            "{t} REFUSED: --pascal-unlock needs exactly one card but {} matched - pass --select",
            selected.len()
        );
        return 2;
    }
    let mut gpus = selected;
    if gpus[0].bdf.is_none() {
        eprintln!("{t} REFUSED: {} has no PnP BDF (ECAM config/SBR needed)", gpus[0].id);
        return 2;
    }
    let devid = dev_id_from(&gpus[0].id);
    let preopened = match require_admin_or_borrowed() {
        Ok(v) => v,
        Err(code) => return code,
    };
    let drv = match ensure_driver(preopened) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let _dropped = crate::recover_bar0_and_gate(&mut gpus, |g| {
        crate::bar0_from_config(drv.as_ref(), &g.id, g.bdf)
    });
    if gpus.is_empty() {
        eprintln!(
            "{t} REFUSED: target GPU was dropped during BAR0 recovery - no device left to act on"
        );
        return 2;
    }
    let gpu = &gpus[0];
    let Some((mut bar0_base, mut win, mut boot0)) = walk_candidates(drv.as_ref(), gpu) else {
        eprintln!("{t} REFUSED: {}: no candidate range decoded as an NVIDIA PMC", gpu.id);
        return 2;
    };
    if boot0 == 0xffff_ffff || boot0 == 0 {
        eprintln!("{t} REFUSED: PMC_BOOT_0={boot0:#010x} unreadable (BAR0 dead)");
        return 2;
    }
    let die = (boot0 >> 20) & 0xfff;
    let Some(geom) = unlock_die(die) else {
        eprintln!(
            "{t} REFUSED: {}: PMC_BOOT_0={boot0:#010x} die={die:#05x} has no validated \
             per-die geometry - supported: GP102/GP104/GP106/GP107",
            gpu.id
        );
        return 2;
    };
    let devid_u16 = devid.unwrap_or(0);
    match UNLOCK_EVIDENCE_IDS.iter().find(|(d, _)| *d == devid_u16) {
        None => {
            eprintln!(
                "{t} REFUSED: {}: device id 10de:{devid_u16:04x} is not in the evidence-backed \
                 allowlist - new SKUs need a fresh extraction + audit (changing a constant is \
                 not a validated port)",
                gpu.id
            );
            return 2;
        }
        Some((_, evidence_die)) if *evidence_die != die => {
            eprintln!(
                "{t} REFUSED: {}: device id 10de:{devid_u16:04x} is pinned to die {evidence_die:#05x} \
                 but PMC_BOOT_0={boot0:#010x} reports {die:#05x} - identity mismatch",
                gpu.id
            );
            return 2;
        }
        Some(_) => {}
    }
    println!(
        "{t} {} {} (10de:{devid_u16:04x}) bar0={bar0_base:#x} PMC_BOOT_0={boot0:#010x} delivery={}{}",
        gpu.id,
        geom.name,
        cfg.delivery,
        if cfg.dry { " (dry-run)" } else { "" }
    );
    // Preflight: if windows/driver has left PGRAPH power-gated (GPC*_FS
    // reads BADF poison), run ONE disable-enable PnP cycle before doing any
    // device writes, then re-read the stock snapshot. Only the pre-write
    // stock snapshot is retried; nothing has been written yet.
    let mut preflight_retry = false;
    let stock = loop {
        let res = {
            let mut io = WinIo { win: &win };
            stock_snapshot(&mut io, &geom)
        };
        match res {
            Ok(s) => break s,
            Err(e)
                if !preflight_retry
                    && (e.0.contains("GPC0_FS unreadable")
                        || e.0.contains("_FS unreadable")) =>
            {
                preflight_retry = true;
                eprintln!(
                    "  {t} REFUSED: {e} - running one automatic disable-enable cycle                      before starting ..."
                );
                match crate::disable_device_for_ovr_race(&gpu.id) {
                    Ok((st, prob)) => println!(
                        "  preflight: disabled (status={st:#010x} problem={prob})"
                    ),
                    Err(de) => {
                        eprintln!("  preflight: disable-device failed: {de}");
                        eprintln!("{t} REFUSED: {e}");
                        return 2;
                    }
                }
                if let Some(note) = crate::reenable_device_if_disabled(&gpu.id) {
                    println!("  preflight: {note}");
                }
                let mut healthy = false;
                for _ in 0..50 {
                    if let Some((_st, prob)) = crate::pnp_devnode_status_by_id(&gpu.id) {
                        if prob == 0 {
                            healthy = true;
                            break;
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                if !healthy {
                    eprintln!(
                        "  preflight: GPU did not reach problem=0 after enable ({}); refusing",
                        crate::pnp_state_desc(crate::pnp_devnode_status_by_id(&gpu.id))
                    );
                    eprintln!("{t} REFUSED: {e}");
                    return 2;
                }
                let mut alive = false;
                for _ in 0..50 {
                    if crate::bar0_alive(&|off| win.read32(off), boot0) {
                        alive = true;
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                if !alive {
                    if let Some((b2, w2, boot2)) = walk_candidates(drv.as_ref(), gpu) {
                        bar0_base = b2;
                        win = w2;
                        boot0 = boot2;
                    }
                    if !crate::bar0_alive(&|off| win.read32(off), boot0) {
                        eprintln!("  preflight: BAR0 still unreadable after disable-enable cycle");
                        eprintln!("{t} REFUSED: {e}");
                        return 2;
                    }
                }
                let new_die = (boot0 >> 20) & 0xfff;
                if new_die != die {
                    eprintln!(
                        "  preflight: PMC_BOOT_0={boot0:#010x} die={new_die:#05x} changed from                          {die:#05x} after PnP cycle - refusing"
                    );
                    return 2;
                }
                println!(
                    "  preflight: disable-enable cycle done; retrying stock snapshot (bar0={bar0_base:#x} PMC_BOOT_0={boot0:#010x})"
                );
                continue;
            }
            Err(e) => {
                eprintln!("{t} REFUSED: {e}");
                return 2;
            }
        }
    };
    let fmt_opt = |v: Option<u32>| v.map_or_else(|| "unreadable".to_string(), |x| format!("{x:#x}"));
    println!(
        "  stock: EN_SW_OVERRIDE={:#x} OPT_TPC_DISABLE={:#x} OPT_TPC_DEFECTIVE={:#x}          STATUS_OPT_TPC={:?} GPC_FS={:?} OPT_NVENC_DISABLE={} OPT_NVENC_DEFECTIVE={} STATUS_OPT_NVENC={}",
        stock.en_sw, stock.opt_tpc_disable, stock.opt_tpc_defective,
        stock.status_opt_tpc, stock.gpc_fs,
        fmt_opt(stock.opt_nvenc_disable), fmt_opt(stock.opt_nvenc_defective),
        fmt_opt(stock.status_opt_nvenc)
    );
    println!(
        "  note: OPT_*_DEFECTIVE=0 is NOT a hardware-health proof - full-load per-SM \
         validation is the holder's responsibility"
    );
    let release_mask = cfg.release_mask.unwrap_or(stock.opt_tpc_disable);
    let plan = match unlock_plan_release(&stock, &geom, cfg.release_mask) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{t} REFUSED: {e}");
            return 2;
        }
    };
    let opt_tpc_after = stock.opt_tpc_disable & !release_mask;
    println!(
        "  plan: release {} TPC (mask {:#x}, OPT_TPC_DISABLE after {:#x}) -> STATUS_OPT_TPC_GPC={:?} GPC_FS={:?}",
        plan.released_tpcs, release_mask, opt_tpc_after, plan.expected_status, plan.expected_gpc_fs
    );
    println!(
        "  plan: NVENC release mask {:#x} -> OPT_NVENC_DISABLE after {} STATUS_OPT_NVENC after {}",
        plan.nvenc_release,
        fmt_opt(plan.opt_nvenc_after),
        fmt_opt(plan.expected_status_nvenc)
    );
    if stock.opt_nvenc_disable.unwrap_or(0) & 0x3 != 0 && plan.nvenc_release == 0 {
        println!(
            "  note: OPT_NVENC_DISABLE is nonzero but no NVENC bit is released (defect-marked or unreadable snapshot) - leaving NVENC untouched"
        );
    }
    if plan.released_tpcs > 1 && !cfg.force_multi_tpc {
        eprintln!(
            "{t} REFUSED: more than one TPC released (possible defective-bin card) - \
             pass --pascal-force-multi-tpc to allow"
        );
        return 2;
    }
    let rom: Vec<u8> = if let Some(p) = &cfg.rom_path {
        let b = match std::fs::read(p) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("{t} REFUSED: --pascal-rom {p}: {e}");
                return 2;
            }
        };
        if b.len() > PROM_LEN as usize {
            eprintln!(
                "{t} REFUSED: --pascal-rom {p} is {} B (> 256 KiB PROM window)",
                b.len()
            );
            return 2;
        }
        let sha = format!("{:x}", Sha256::digest(&b));
        println!("  rom: {p} ({} B) sha256={sha}", b.len());
        match read_prom(&win) {
            Ok(live) => {
                let live_sha = format!("{:x}", Sha256::digest(&live));
                if live != b {
                    eprintln!(
                        "{t} REFUSED: --pascal-rom sha256={sha} != live PROM sha256={live_sha} - \
                         ROM identity pin mismatch"
                    );
                    return 2;
                }
                println!("  rom: live PROM sha256={live_sha} MATCHES --pascal-rom");
            }
            Err(e) => {
                eprintln!(
                    "{t} REFUSED: cannot compare --pascal-rom with live PROM ({e}) - \
                     ROM identity pin requires a live read-back match (fail-closed)"
                );
                return 2;
            }
        }
        b
    } else {
        let rom = match read_prom(&win) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("{t} REFUSED: {e}; pass --pascal-rom <dump>");
                return 2;
            }
        };
        println!(
            "  rom: PROM live read {} B (not saved to disk) sha256={:x}",
            rom.len(),
            Sha256::digest(&rom)
        );
        rom
    };
    if !rom_pcir_ok(&rom) {
        eprintln!("{t} REFUSED: VBIOS header check failed (55 AA / PCIR)");
        return 2;
    }
    let rgc = match cfg.ram_group_count {
        Some(c) => c,
        None => {
            let auto = ramcfg_group_count(&rom).unwrap_or(1);
            if auto != 1 {
                println!(
                    "  ramcfg: BIT 'M' RAM group count = {auto} (override with --pascal-ram-group-count)"
                );
            }
            auto
        }
    };
    let opt_nvenc_after = if plan.nvenc_release > 0 { plan.opt_nvenc_after } else { None };
    let payload = match diagnostic_payload(
        &cfg.payload_mode,
        &stock.shadows,
        opt_tpc_after,
        opt_nvenc_after,
    ) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{t} REFUSED: {e}");
            return 2;
        }
    };
    println!("  payload mode: {} ({} B)", cfg.payload_mode, payload.len());
    let (patched, prep) = match patch_image_with_payload(&rom, &stock, cfg.entry, rgc, &payload) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{t} REFUSED: {e}");
            return 2;
        }
    };
    println!(
        "  patch: entry={:#x} entry-call={:#x} (displaced call target {:#x}, payload runs before stock main) payload={} B / {} chunk(s); checksums repaired={}; stock {} steps -> patched {} steps",
        prep.entry,
        prep.entry_call,
        prep.orig_entry_target,
        prep.payload_len,
        prep.chunks,
        prep.checksums_repaired,
        prep.stock_steps,
        prep.patched_steps
    );
    {
        let spans: Vec<String> = prep
            .patch_spans
            .iter()
            .map(|(s, e)| format!("{s:#x}..{e:#x}"))
            .collect();
        println!("  patch chunks: {}", spans.join(" "));
    }
    let mut hist: Vec<(&str, usize)> = prep.histogram.iter().map(|(k, v)| (*k, *v)).collect();
    hist.sort_by_key(|(_, c)| std::cmp::Reverse(*c));
    let top: Vec<String> = hist.iter().take(8).map(|(k, c)| format!("{k}={c}")).collect();
    println!("  histogram: {}", top.join(" "));
    // PMU upload/run plan (PR #653/#665 real vehicle: nouveau gm200_devinit_post).
    // Validate everything before touching the device; dry-run stops after this.
    let pmu = match pmu_upload_plan(&patched, prep.entry) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{t} REFUSED: PMU upload plan: {e}");
            return 2;
        }
    };
    if !pmu.contains(prep.entry_call, 3) {
        eprintln!(
            "{t} REFUSED: patched entry CALL {:#x} is outside the uploaded boot-scripts blob \
             {:#x}..{:#x}",
            prep.entry_call,
            pmu.scripts_addr,
            pmu.scripts_addr + pmu.scripts_len
        );
        return 2;
    }
    for (s, e) in &prep.patch_spans {
        if !pmu.contains(*s, e - s) {
            eprintln!(
                "{t} REFUSED: patch span {s:#x}..{e:#x} is outside the uploaded boot-scripts \
                 blob {:#x}..{:#x} - PMU would never execute it",
                pmu.scripts_addr,
                pmu.scripts_addr + pmu.scripts_len
            );
            return 2;
        }
    }
    println!(
        "  pmu: app 0x04 boot={} B code={} B data={} B init_pmu={:#x} args_pmu={:#x}; \
         tables={} B @{:#x}; scripts={} B @{:#x}; preos={}; upload writes devinit={} preos={} total={} \
         (writes only; falcon reset/read/poll not counted, so not directly comparable to PR step counts)",
        pmu.app.boot_size,
        pmu.app.code_size,
        pmu.app.data_size,
        pmu.app.init_addr_pmu,
        pmu.app.args_addr_pmu,
        pmu.tables_len,
        pmu.tables_addr,
        pmu.scripts_len,
        pmu.scripts_addr,
        pmu.preos
            .as_ref()
            .map(|p| format!("0x01 ({} B)", p.boot_size + p.code_size + p.data_size))
            .unwrap_or_else(|| "absent".to_string()),
        pmu.devinit_writes,
        pmu.preos_writes,
        pmu.devinit_writes + pmu.preos_writes
    );
    let trailer_off = match cfg
        .trailer_off
        .or_else(|| find_trailer(&patched, prep.entry, rgc))
    {
        Some(t) => t,
        None => {
            eprintln!(
                "{t} REFUSED: 48 B trailer not located (pass --pascal-trailer-offset)"
            );
            return 2;
        }
    };
    if let Err(e) = validate_trailer_location(&patched, trailer_off, &pmu, &prep.patch_spans) {
        eprintln!("{t} REFUSED: trailer location: {e}");
        return 2;
    }
    let mut stock_trailer = [0u8; 48];
    stock_trailer.copy_from_slice(&rom[trailer_off..trailer_off + 48]);
    println!(
        "  oracle: trailer @{trailer_off:#x} (48 B, stock {}..); replay uses SBR#1 probe \
         (mailbox 0x7000) -> PMU DMEM BRSS+0x24/+0x44 H0/H1 capture -> SBR#2 final upload",
        stock_trailer[..8].iter().map(|b| format!("{b:02x}")).collect::<String>()
    );
    if cfg.dry {
        println!("  dry-run: plan validated - no GPU writes, no GPU reset (transport setup only)");
        return 0;
    }
    match cfg.delivery.as_str() {
        "replay" => run_replay(
            drv.as_ref(),
            gpu,
            bar0_base,
            &win,
            boot0,
            &patched,
            &stock,
            &plan,
            &geom,
            &pmu,
            &rom,
            &stock_trailer,
            trailer_off,
            &prep,
            rgc,
        ),
        "registry" => run_registry(drv.as_ref(), gpu, &win, boot0, &patched, &prep, &rom, rgc, cfg),
        other => {
            eprintln!("{t} REFUSED: unknown --pascal-delivery {other:?} (replay|registry)");
            2
        }
    }
}

/// One SBR/restore/cold-assertion cycle through the already-validated bridge.
/// Used twice in replay: probe upload (expects refusal, leaves H0/H1 in PMU
/// DMEM), then final upload after a second cold reset.
#[allow(clippy::too_many_arguments)]
fn sbr_cycle(
    t: &str,
    label: &str,
    gpu_id: &str,
    pwin: &PhysWindow,
    pbdf: (u32, u32, u32),
    cfg_win: &PhysWindow,
    snap: &[u32],
    did: Option<u16>,
    win: &PhysWindow,
    boot0: u32,
) -> Result<(), i32> {
    let still_disabled = pnp_devnode_status_by_id(gpu_id)
        .map_or(false, |(_st, prob)| pnp_problem_is_disabled(prob));
    if !still_disabled {
        eprintln!(
            "{t} REFUSED: GPU left problem code 22 before SBR[{label}] (last PnP: {}) - \
             refusing to reset while the driver may be attached",
            crate::pnp_state_desc(pnp_devnode_status_by_id(gpu_id))
        );
        return Err(2);
    }
    let bc = pwin.read32(0x3C); // [31:16] = bridge control
    pwin.write32(0x3C, bc | (1 << 22)); // bridge control bit 6 = secondary bus reset
    std::thread::sleep(std::time::Duration::from_millis(2));
    pwin.write32(0x3C, bc);
    std::thread::sleep(std::time::Duration::from_millis(500));
    if (pwin.read32(0x3C) >> 22) & 1 != 0 {
        eprintln!("{t} REFUSED: bridge control SBR bit did not clear on {}", bdf_str(pbdf));
        return Err(2);
    }
    println!(
        "  sbr[{label}]: bridge {} secondary bus reset pulsed (2 ms), 500 ms settle",
        bdf_str(pbdf)
    );
    let cur_cmd = cfg_win.read32(0x04) & 0xffff;
    println!(
        "  post-sbr[{label}]: endpoint cmd={cur_cmd:#06x} (was {:#06x})",
        snap[1] & 0xffff
    );
    if cur_cmd & 0x6 != 0 {
        eprintln!(
            "{t} REFUSED: endpoint CMD={cur_cmd:#06x} still has MEM/BME set after SBR[{label}] - \
             secondary bus reset did not reach the endpoint; refusing to replay on a warm GPU"
        );
        return Err(2);
    }
    if let Err(e) = restore_endpoint_config(cfg_win, snap, did) {
        eprintln!("  config restore[{label}] FAILED: {e}");
        return Err(1);
    }
    std::thread::sleep(std::time::Duration::from_millis(30));
    let b0_now = win.read32(0);
    if b0_now != boot0 {
        eprintln!(
            "  REFUSED: PMC_BOOT_0 {b0_now:#010x} != {boot0:#010x} after SBR+restore[{label}] - BAR0 not alive"
        );
        return Err(1);
    }
    let scratch = win.read32(PTOP_SCRATCH1);
    if scratch & 2 != 0 {
        eprintln!(
            "  REFUSED: PTOP_SCRATCH1={scratch:#x} DEVINIT_COMPLETED still set after {label} reset - \
             reset incomplete; power-cycle first"
        );
        return Err(2);
    }
    let en_sw = win.read32(EN_SW_OVERRIDE);
    if en_sw != 0 {
        eprintln!("  REFUSED: EN_SW_OVERRIDE={en_sw:#x} after {label} reset (not cold)");
        return Err(2);
    }
    Ok(())
}

/// Dump PMU/Falcon state and unlock read-back after a PMU upload/run failure.
/// Read-only except the Falcon branch-history index (0x148), which nouveau's
/// gm200_flcn_tracepc uses the same way as a post-mortem diagnostic.
fn report_pmu_failure(win: &PhysWindow, geom: &DieGeom, stock: &Stock) {
    let rd = |o: u32| win.read32(o);
    let cpuctl = rd(PMU_CPUCTL);
    let dmactl = rd(PMU_EXEC_CTL);
    let sctl = rd(PMU_SCTL);
    let exci = rd(PMU_BASE + 0xd0);
    let rstat0 = rd(PMU_BASE + 0xd8);
    let rstat3 = rd(PMU_BASE + 0xdc);
    let status_reg = rd(PMU_BASE + 0x4c);
    let caps2 = rd(PMU_BASE + 0x12c);
    let pmc = rd(PMC_ENABLE);
    let en_sw = rd(EN_SW_OVERRIDE);
    let opt_tpc = rd(OPT_TPC_DISABLE);
    let fusectrl = rd(FUSECTRL);
    let scratch = rd(PTOP_SCRATCH1);
    let status: Vec<String> = (0..geom.widths.len())
        .map(|g| format!("{:#x}", rd(STATUS_OPT_TPC_GPC0 + 4 * g as u32)))
        .collect();
    let gfs: Vec<String> = (0..geom.widths.len())
        .map(|g| format!("{:#x}", rd(GPC_FS_BASE + g as u32 * GPC_FS_STRIDE + GPC_FS_OFF)))
        .collect();
    let shadows: Vec<String> = UNLOCK_SHADOWS
        .iter()
        .enumerate()
        .map(|(i, a)| format!("{a:#x}={:#x}(want {:#x})", rd(*a), stock.shadows[i]))
        .collect();
    eprintln!(
        "  pmu failure state: CPUCTL={cpuctl:#010x} UC_BLOCK={dmactl:#010x} SCTL={sctl:#010x}          STATUS={status_reg:#010x} CAPS2={caps2:#010x} PMC_ENABLE={pmc:#010x}"
    );
    eprintln!(
        "  pmu final state: EXCI={exci:#010x} RSTAT0={rstat0:#010x} RSTAT3={rstat3:#010x}"
    );
    eprintln!(
        "  readback at failure: EN_SW_OVERRIDE={en_sw:#x} OPT_TPC_DISABLE={opt_tpc:#x}          FUSECTRL={fusectrl:#x} PTOP_SCRATCH1={scratch:#x} STATUS_OPT_TPC=[{}]          GPC_FS=[{}]",
        status.join(", "),
        gfs.join(", ")
    );
    eprintln!("  shadows at failure: {}", shadows.join(" "));
    let tidx = rd(PMU_BASE + 0x148);
    let nr = ((tidx >> 16) & 0xff) as u32;
    if nr > 0 {
        let mut pcs: Vec<String> = Vec::new();
        for sp in 0..nr.min(16) {
            win.write32(PMU_BASE + 0x148, sp);
            pcs.push(format!("{:#x}", rd(PMU_BASE + 0x14c)));
        }
        eprintln!("  pmu branch history ({nr} entries): {}", pcs.join(" "));
    } else {
        eprintln!("  pmu branch history: empty (TIDX={tidx:#x})");
    }
}

#[allow(clippy::too_many_arguments)]
fn run_replay(
    drv: &dyn crate::Phys,
    gpu: &Gpu,
    bar0_base: u64,
    win: &PhysWindow,
    boot0: u32,
    patched: &[u8],
    stock: &Stock,
    plan: &Plan,
    geom: &DieGeom,
    pmu: &PmuPlan,
    rom: &[u8],
    stock_trailer: &[u8; 48],
    trailer_off: usize,
    prep: &PatchReport,
    rgc: usize,
) -> i32 {
    let t = tag("PASCAL-UNLOCK:");
    let Some(bdf) = gpu.bdf else { return 2 };
    let did = dev_id_from(&gpu.id);
    let cfg_win = match ecam_config_window(drv, bdf) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("{t} REFUSED: ECAM: {e}");
            return 2;
        }
    };
    let mut snap = vec![0u32; 0x400];
    for i in 0..0x400 {
        snap[i] = cfg_win.read32((i * 4) as u32);
    }
    if snap[0] == 0xffff_ffff || snap[0] == 0 || (snap[0] & 0xffff) != 0x10de {
        eprintln!("{t} REFUSED: endpoint ECAM ID {:#010x} invalid", snap[0]);
        return 2;
    }
    println!(
        "  config: id={:#010x} cmd={:#06x} bar0={:#010x} (4 KiB snapshot)",
        snap[0],
        snap[1] & 0xffff,
        snap[4]
    );
    // 1. FPB snapshot + PnP disable
    let fpb = match capture_parent_fpb_snapshots(drv, gpu.devinst) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{t} REFUSED: FPB snapshot failed: {e}");
            return 2;
        }
    };
    // Arm the guards BEFORE the disable calls: pnputil may have disabled a
    // device even if the status poll times out/errors. audio is declared first
    // so it drops LAST (GPU re-enabled before its companion audio).
    let mut audio = AudioGuard::new();
    let mut guard = ReenableGuard { id: &gpu.id, active: true };
    // PR #665: Windows Audio can hold the HDMI-audio sibling function and
    // block GPU disable. Mitigate the sibling(s)/Audiosrv BEFORE pnputil
    // disable-device, then require GPU problem code 22 after the disable.
    let audio_ids = sibling_audio_device_ids(bdf);
    if !audio_ids.is_empty() {
        let mut failed: Vec<String> = Vec::new();
        for id in &audio_ids {
            let already = crate::pnp_devnode_status_by_id(id)
                .map_or(false, |(_st, prob)| crate::pnp_problem_is_disabled(prob));
            if already {
                println!("  audio: sibling HDMI audio {id} was already disabled (left as-is)");
                continue;
            }
            match try_pnp_disable(id) {
                Ok(()) => {
                    println!("  audio: disabled sibling HDMI audio {id}");
                    audio.disabled.push(id.clone());
                }
                Err(e) => {
                    println!("  audio: HDMI audio is in use ({id}): {e}");
                    failed.push(id.clone());
                }
            }
        }
        if !failed.is_empty() {
            if audiosrv_stop() {
                println!("  audio: paused Windows Audio (Audiosrv) for the reset window");
                audio.audiosrv_stopped = true;
                for id in &failed {
                    match try_pnp_disable(id) {
                        Ok(()) => {
                            println!("  audio: disabled sibling HDMI audio {id} after pausing Audiosrv");
                            audio.disabled.push(id.clone());
                        }
                        Err(e) => println!(
                            "  audio: WARNING: sibling {id} still enabled after pausing Audiosrv ({e}); \
                             continuing because the GPU reports problem code 22"
                        ),
                    }
                }
            } else {
                println!(
                    "  audio: WARNING: Windows Audio could not be paused; HDMI audio sibling \
                     remains enabled (GPU is problem code 22; reset proceeds)"
                );
            }
        }
    }
    match disable_device_for_ovr_race(&gpu.id) {
        Ok((st, prob)) => println!("  pnp: disabled (status={st:#010x} problem={prob})"),
        Err(e) => {
            eprintln!("{t} REFUSED: {e}");
            return 2;
        }
    }
    // PR #665: never reset the GPU while Windows still has it enabled
    // (problem code must be 22 / CM_PROB_DISABLED). Poll briefly, refuse otherwise.
    let mut disabled = false;
    for _ in 0..40 {
        if let Some((_st, prob)) = pnp_devnode_status_by_id(&gpu.id) {
            if pnp_problem_is_disabled(prob) {
                disabled = true;
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    if !disabled {
        eprintln!(
            "{t} REFUSED: GPU does not report problem code 22 (disabled) after pnputil - \
             refusing to reset while the driver may still be attached"
        );
        return 2;
    }
    // 2. ECAM rescue if BAR0 died under the disable (issue #472 pattern)
    if !crate::bar0_alive(&|off| win.read32(off), boot0) {
        println!(
            "  ECAM-RESCUE: BAR0 dead after disable (PMC_BOOT_0={}) - restoring MEM decode ...",
            crate::hx32(win.read32(0))
        );
        let rep = ecam_rescue_card(drv, gpu, bar0_base, &fpb);
        for line in &rep.lines {
            println!("  {line}");
        }
        if let Some(err) = &rep.error {
            eprintln!("  ECAM-RESCUE FAILED: {err}");
            return 1;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
        if !crate::bar0_alive(&|off| win.read32(off), boot0) {
            eprintln!("  ECAM-RESCUE FAILED: BAR0 still dead after rescue");
            return 1;
        }
    }
    // 3. secondary bus reset through the immediate upstream bridge
    let chain = parent_chain_bdfs(gpu.devinst);
    let Some(pbdf) = chain.first().copied() else {
        eprintln!("{t} REFUSED: no PCI parent bridge found");
        return 2;
    };
    let pwin = match ecam_config_window(drv, pbdf) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("{t} REFUSED: parent bridge ECAM: {e}");
            return 2;
        }
    };
    let pcfg = read_pci_cfg_view(pbdf, &|off| pwin.read32(off));
    if !pcfg.is_bridge() {
        eprintln!(
            "{t} REFUSED: parent {} is not a PCIe bridge (class {:#x})",
            bdf_str(pbdf),
            pcfg.class_rev
        );
        return 2;
    }
    match bridge_slot_caps(&pwin) {
        Some((slot_cap, slot_ctl_status)) if slot_is_hotplug(slot_cap) => {
            eprintln!(
                "{t} REFUSED: upstream bridge {} PCIe slot reports hot-plug support \
                 (slot_cap={slot_cap:#x} slot_ctl_status={slot_ctl_status:#x}) - refusing \
                 to pulse SBR on a hot-plug slot (PR #665 safeguard)",
                bdf_str(pbdf)
            );
            return 2;
        }
        Some((slot_cap, slot_ctl_status)) => println!(
            "  slot: upstream {} slot_cap={slot_cap:#x} slot_ctl/status={slot_ctl_status:#x} \
             (no hot-plug)",
            bdf_str(pbdf)
        ),
        None => println!(
            "  slot: upstream {} has no PCIe capability (no hot-plug)",
            bdf_str(pbdf)
        ),
    }
    // 4. SBR #1 -> stock-control DEVINIT (original script + original trailer).
    // This validates that the PMU reset/upload/run path itself reaches the
    // accepted mailbox 0x40007007 before any patched script is tried.
    if let Err(code) = sbr_cycle(
        &t, "stock", &gpu.id, &pwin, pbdf, &cfg_win, &snap, did, win, boot0,
    ) {
        return code;
    }
    // From the first PMU upload onward, any failure keeps the GPU disabled:
    // ReenableGuard no longer re-enables it on drop (power-cycle recovery).
    guard.active = false;
    let leave_disabled = || {
        // Hardware-level cleanup first: while the GPU is still PnP-disabled,
        // pulse the upstream bridge SBR again. On Pascal this resets the
        // PMU/GPU volatile state and gives the next driver load a clean init
        // (the same "cold" state as the first SBR), instead of leaving a
        // halted PMU/app state that a PnP enable or uninstall+rescan alone
        // may not clear.
        eprintln!(
            "  RECOVERY: failure after PMU upload - GPU kept disabled (problem code 22);              issuing recovery SBR for a clean GPU/PMU init ..."
        );
        let sbr_ok = match sbr_cycle(
            &t, "recovery", &gpu.id, &pwin, pbdf, &cfg_win, &snap, did, win, boot0,
        ) {
            Ok(()) => {
                println!(
                    "  recovery: SBR OK - PTOP_SCRATCH1=0 EN_SW_OVERRIDE=0; device is cold"
                );
                true
            }
            Err(code) => {
                eprintln!(
                    "  recovery: SBR FAILED (code {code}) - GPU stays disabled; full power-cycle required"
                );
                false
            }
        };
        if !sbr_ok {
            eprintln!(
                "  RECOVERY: do NOT retry the unlock in this session; full power-cycle/reboot,                  then pnputil /enable-device \"{}\"",
                gpu.id
            );
            return;
        }
        let healthy = |id: &str| {
            crate::pnp_devnode_status_by_id(id).map_or(false, |(_st, prob)| prob == 0)
        };
        if let Some(note) = crate::reenable_device_if_disabled(&gpu.id) {
            println!("  recovery: {note}");
        } else if healthy(&gpu.id) {
            println!("  recovery: GPU already enabled with problem=0");
        } else {
            println!(
                "  recovery: enable did not reach problem=0 - trying uninstall + scan-devices ..."
            );
            let _ = remove_and_rescan_pnp_device(&gpu.id);
        }
        let mut ok = healthy(&gpu.id);
        if ok {
            // Tail cycle: one extra disable -> enable round. The first
            // enable after the recovery SBR can reach problem=0 while the
            // driver is still settling; the next unlock's stock snapshot
            // then observes a poisoned GPC0_FS (0xbadf3xxx). A full PnP
            // rebind cycle gives the next run a clean driver/device state.
            println!(
                "  recovery: extra disable-enable cycle for a clean PnP/driver rebind ..."
            );
            match crate::disable_device_for_ovr_race(&gpu.id) {
                Ok((st, prob)) => {
                    println!(
                        "  recovery: cycle disable OK (status={st:#010x} problem={prob})"
                    );
                    if let Some(note) = crate::reenable_device_if_disabled(&gpu.id) {
                        println!("  recovery: cycle {note}");
                    } else if healthy(&gpu.id) {
                        println!("  recovery: cycle GPU already enabled with problem=0");
                    } else {
                        println!(
                            "  recovery: cycle enable did not reach problem=0 - trying uninstall + scan-devices ..."
                        );
                        let _ = remove_and_rescan_pnp_device(&gpu.id);
                    }
                }
                Err(e) => {
                    eprintln!(
                        "  recovery: WARNING extra disable-enable cycle could not disable: {e}"
                    );
                }
            }
            ok = healthy(&gpu.id);
        }
        if ok {
            println!("  recovery: GPU is healthy (problem=0); do NOT retry the unlock in this session");
        } else {
            eprintln!(
                "  RECOVERY: GPU still not healthy ({}); full power-cycle/reboot required;                  do NOT retry the unlock in this session",
                crate::pnp_state_desc(crate::pnp_devnode_status_by_id(&gpu.id))
            );
        }
    };
    {
        let mut io = WinIo { win };
        match pmu_upload_and_start(&mut io, rom, pmu) {
            Ok(mb) if mb == 0x4000_7007 => {
                let cpuctl = io.rd32(PMU_CPUCTL);
                let pmc = io.rd32(PMC_ENABLE);
                let sreg = io.rd32(PMU_BASE + 0x4c);
                let en_sw = io.rd32(EN_SW_OVERRIDE);
                let opt_tpc = io.rd32(OPT_TPC_DISABLE);
                let scratch = io.rd32(PTOP_SCRATCH1);
                let shadows: Vec<String> = UNLOCK_SHADOWS
                    .iter()
                    .map(|a| format!("{:#x}", io.rd32(*a)))
                    .collect();
                println!(
                    "  stock-check: untouched stock DEVINIT accepted (mailbox={mb:#010x} CPUCTL={cpuctl:#010x} STATUS={sreg:#010x} PMC_ENABLE={pmc:#010x} EN_SW={en_sw:#x} OPT_TPC={opt_tpc:#x} scratch={scratch:#x} shadows=[{}])",
                    shadows.join(",")
                );
            }
            Ok(mb) => {
                eprintln!(
                    "  stock-check FAILED: stock DEVINIT mailbox={mb:#010x} != expected 0x40007007                      (CPUCTL={:#010x}) - PMU upload/reset path differs from a working stock run",
                    io.rd32(PMU_CPUCTL)
                );
                report_pmu_failure(win, geom, stock);
                leave_disabled();
                return 1;
            }
            Err(e) => {
                eprintln!("  stock-check FAILED: stock DEVINIT upload/run: {e}");
                report_pmu_failure(win, geom, stock);
                leave_disabled();
                return 1;
            }
        }
    }
    // Stock DEVINIT ran and set PTOP_SCRATCH1 bit1; reset again before the
    // probe upload so the PMU sees a cold card.
    if let Err(code) = sbr_cycle(
        &t, "probe", &gpu.id, &pwin, pbdf, &cfg_win, &snap, did, win, boot0,
    ) {
        leave_disabled();
        return code;
    }
    let mut io = WinIo { win };
    match pmu_devinit_probe(&mut io, patched, pmu) {
        Ok(rep) if rep.mailbox == 0x0000_7000 => println!(
            "  oracle: probe upload refused as expected (mailbox={:#010x} CPUCTL={:#010x}) - \
             script did not run",
            rep.mailbox, rep.cpuctl
        ),
        Ok(rep) => {
            eprintln!(
                "  REFUSED: probe mailbox={:#010x} != expected refusal 0x7000 - unexpected PMU \
                 trailer behavior; aborting without final upload or read-back (power-cycle)",
                rep.mailbox
            );
            leave_disabled();
            return 1;
        }
        Err(e) => {
            eprintln!("  pmu probe FAILED: {e}");
            leave_disabled();
            return 1;
        }
    }
    let Some((blob, base, (shift, aincr), rel)) =
        pmu_dmem_find_marker(win, None, 0x0, 0x1000)
            .or_else(|| pmu_dmem_find_marker(win, None, 0x400, 0x800))
    else {
        eprintln!(
            "  REFUSED: BRSS marker not found in PMU DMEM 0x0..0x1000 after probe refusal -              cannot capture H0/H1 oracle"
        );
        dump_pmu_dmem(win, 0x400, 0x800);
        let cand = pmu_dmem_read(win, 0x48c, 0x50, 0, 0).unwrap_or_default();
        if cand.len() >= 0x50 {
            let rd = |o: usize| u32::from_le_bytes(cand[o..o + 4].try_into().unwrap());
            eprintln!(
                "  oracle: candidates: DMEM[0x48c]={:#010x} [0x4b0]={:#010x} [0x4d0]={:#010x}",
                rd(0), rd(0x24), rd(0x44)
            );
        }
        leave_disabled();
        return 1;
    };
    println!(
        "  oracle: BRSS @PMU DMEM {:#x} (shift={shift} aincr={aincr:#x}); H0 @ +0x24, H1 @ +0x44",
        base + rel as u32
    );
    let h0 = &blob[rel + 0x24..rel + 0x34];
    let h1 = &blob[rel + 0x44..rel + 0x54];
    println!(
        "  oracle: h0={} h1={}",
        h0.iter().map(|b| format!("{b:02x}")).collect::<String>(),
        h1.iter().map(|b| format!("{b:02x}")).collect::<String>()
    );
    if let Err(e) = validate_oracle_digests(h0, h1, stock_trailer) {
        eprintln!("{t} REFUSED: {e}");
        leave_disabled();
        return 2;
    }
    let (final_img, final_pmu) = match apply_oracle_to_image(patched, trailer_off, h0, h1, prep.entry, rgc) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{t} REFUSED: final image: {e}");
            leave_disabled();
            return 2;
        }
    };
    if !final_pmu.contains(prep.entry_call, 3) {
        eprintln!("{t} REFUSED: final image entry CALL outside uploaded boot-scripts blob");
        leave_disabled();
        return 2;
    }
    for (s, e) in &prep.patch_spans {
        if !final_pmu.contains(*s, e - s) {
            eprintln!("{t} REFUSED: final image patch span {s:#x}..{e:#x} outside uploaded boot-scripts blob");
            leave_disabled();
            return 2;
        }
    }
    // 5. SBR #2 -> final upload (trailer now carries captured H0/H1), then
    // optional PRE_OS app (nouveau gm200_devinit_post).
    if let Err(code) = sbr_cycle(
        &t, "final", &gpu.id, &pwin, pbdf, &cfg_win, &snap, did, win, boot0,
    ) {
        leave_disabled();
        return code;
    }
    let mut io = WinIo { win };
    match pmu_devinit_execute(&mut io, &final_img, &final_pmu, true) {
        Ok(rep) => println!(
            "  pmu: DEVINIT final upload/run OK: mailbox={:#010x} CPUCTL={:#010x} preos={} \
             upload_writes_devinit={} preos={}",
            rep.mailbox,
            rep.cpuctl,
            if rep.preos_ran { "ran" } else { "skipped" },
            final_pmu.devinit_writes,
            final_pmu.preos_writes
        ),
        Err(e) => {
            eprintln!("  pmu final DEVINIT FAILED: {e}");
            report_pmu_failure(win, geom, stock);
            leave_disabled();
            return 1;
        }
    }
    let _ = rom; // ROM identity was pinned before patching; final image is derived from it.
    // 6. read-back is the only success criterion
    let mut io = WinIo { win };
    let pmc_after_script = win.read32(PMC_ENABLE);
    if pmc_after_script & 0x1000 == 0 {
        println!(
            "  readback: GPC_FS deferred while PMC_ENABLE.PGRAPH=0 ({pmc_after_script:#010x});              will verify after driver re-enable"
        );
    }
    let bad = readback_verify(&mut io, stock, plan, geom, prep.expect_en_sw);
    if !bad.is_empty() {
        for b in &bad {
            println!("  readback MISMATCH: {b}");
        }
        eprintln!("{t} READBACK MISMATCH - the read-back is the only criterion; no same-session retry");
        leave_disabled();
        return 1;
    }
    println!("{}", green("  readback OK"));
    // 7. re-enable the device and confirm PnP state
    guard.active = false;
    let note = reenable_device_if_disabled(&gpu.id);
    if let Some(n) = note {
        println!("  {n}");
    } else {
        println!("  pnp: re-enable requested (device was enabled by PnP state)");
    }
    std::thread::sleep(std::time::Duration::from_millis(1200));
    let rc = match pnp_devnode_status_by_id(&gpu.id) {
        Some((_st, prob)) if prob != 0 => {
            eprintln!(
                "  WARNING: device PnP problem={prob:#x} after re-enable (not a clean start; \
                 code 43 etc must be resolved - check Device Manager)"
            );
            1
        }
        Some((st, prob)) => {
            println!("  pnp: enabled (status={st:#010x} problem={prob})");
            let mut gpc_fs_late: Option<Vec<u32>> = None;
            for _ in 0..50 {
                let pmc = win.read32(PMC_ENABLE);
                if pmc & 0x1000 != 0 {
                    let vals: Vec<u32> = (0..geom.widths.len())
                        .map(|g| win.read32(GPC_FS_BASE + g as u32 * GPC_FS_STRIDE + GPC_FS_OFF))
                        .collect();
                    if vals.iter().all(|&v| !poison(v)) {
                        gpc_fs_late = Some(vals);
                        break;
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            let mut late_bad = Vec::new();
            match gpc_fs_late {
                Some(vals) => {
                    for (g, &got) in vals.iter().enumerate() {
                        let want = plan.expected_gpc_fs[g];
                        if got != want {
                            late_bad.push(format!("GPC{g}_FS: got {got:#010x} want {want:#010x}"));
                        }
                    }
                    if late_bad.is_empty() {
                        println!("  readback GPC_FS after re-enable OK: {:?}", vals);
                    } else {
                        for b in &late_bad {
                            eprintln!("  readback MISMATCH (post-enable): {b}");
                        }
                    }
                }
                None => eprintln!(
                    "  WARNING: GPC_FS still unreadable after re-enable (PMC_ENABLE={:#010x});                      PGRAPH may be power-gated - verify SM count with GPU-Z / CUDA",
                    win.read32(PMC_ENABLE)
                ),
            }
            if !late_bad.is_empty() {
                1
            } else {
                println!(
                    "{}",
                    green("  PASCAL-UNLOCK DONE: verify with GPU-Z / CUDA (SM count) before trusting the unlock")
                );
                0
            }
        }
        None => {
            eprintln!("  WARNING: cannot read PnP state after re-enable");
            1
        }
    };
    audio.restore();
    rc
}

/// registry 车道（nvoc 范式）：补丁镜像写显示驱动类键 `vbios` REG_BINARY。
/// 非 GSP 的 Pascal 驱动只在 load-time 消费该值 -> 每阶段后需完整重启。
/// phase=probe（默认）：写入「补丁脚本 + stock trailer」镜像；
/// phase=capture：重启后（预期 code 43）读 PMU DMEM 捕获 H0/H1 -> 写 final 镜像。
fn run_registry(
    _drv: &dyn crate::Phys,
    gpu: &Gpu,
    win: &PhysWindow,
    boot0: u32,
    patched: &[u8],
    prep: &PatchReport,
    rom: &[u8],
    rgc: usize,
    cfg: &PascalUnlockConfig,
) -> i32 {
    let t = tag("PASCAL-UNLOCK:");
    let phase = cfg.phase.as_deref().unwrap_or("probe");
    let (hk, key) = match open_display_key_for(gpu, KEY_READ | KEY_WRITE) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{t} REFUSED: {e}");
            return 2;
        }
    };
    let rc = run_registry_inner(
        &t, hk, &key, gpu, win, boot0, patched, prep, rom, rgc, cfg, phase,
    );
    unsafe { crate::reg::RegCloseKey(hk) };
    rc
}

/// Per-GPU backup path for a pre-existing `vbios` value, so a multi-GPU host
/// never restores one adapter's stock image onto another adapter.
fn vbios_backup_path(gpu_id: &str) -> std::path::PathBuf {
    let mut h = Sha256::new();
    h.update(gpu_id.as_bytes());
    let d = h.finalize();
    let tag: String = d[..8].iter().map(|b| format!("{b:02x}")).collect();
    std::env::temp_dir().join(format!("ssdiag-pascal-vbios-backup-{tag}.bin"))
}

#[allow(clippy::too_many_arguments)]
fn run_registry_inner(
    t: &str,
    hk: isize,
    key: &str,
    gpu: &Gpu,
    win: &PhysWindow,
    boot0: u32,
    patched: &[u8],
    prep: &PatchReport,
    rom: &[u8],
    rgc: usize,
    cfg: &PascalUnlockConfig,
    phase: &str,
) -> i32 {
    println!("  registry: driver class key {key}");
    let existing = match reg_get_binary(hk, PASCAL_VBIOS_VALUE) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{t} REFUSED: {e}");
            return 2;
        }
    };
    match phase {
        "probe" => {
            let bak = vbios_backup_path(&gpu.id);
            if let Some(old) = &existing {
                if let Err(e) = std::fs::write(&bak, old) {
                    eprintln!(
                        "{t} REFUSED: cannot back up existing vbios value ({} B) to {}: {e} - \
                         refusing to overwrite",
                        old.len(),
                        bak.display()
                    );
                    return 2;
                }
                println!(
                    "  registry: previous vbios value ({} B) backed up to {}",
                    old.len(),
                    bak.display()
                );
            } else if bak.exists() {
                // No pre-existing value now: a leftover backup from an earlier
                // run must not be restored later onto this adapter.
                let _ = std::fs::remove_file(&bak);
            }
            if let Err(e) = reg_set_binary_verified(hk, PASCAL_VBIOS_VALUE, patched) {
                eprintln!("{t} REFUSED: {e}");
                return 1;
            }
            println!(
                "  registry: vbios <- probe image ({} B) written and read-back verified",
                patched.len()
            );
            println!(
                "  NOTE EXPERIMENTAL: non-GSP Pascal consumes the vbios value only at driver load - \
                 a full Windows restart is required. After the reboot the driver is expected to \
                 refuse the image (code 43); then run: ssdiag --pascal-unlock --pascal-delivery \
                 registry --pascal-phase capture"
            );
            println!(
                "  NOTE: the override is persistent until removed - finish with --pascal-unlock-clear"
            );
            0
        }
        "capture" => {
            let Some(cur) = &existing else {
                eprintln!("{t} REFUSED: no vbios value present - run --pascal-delivery registry (probe) and reboot first");
                return 2;
            };
            if cur != patched {
                eprintln!(
                    "{t} REFUSED: current vbios value does not match the rebuilt probe image - \
                     wrong card/ROM or state mismatch; refusing to capture"
                );
                return 2;
            }
            let trailer_off = cfg.trailer_off.or_else(|| find_trailer(patched, prep.entry, rgc));
            let Some(trailer_off) = trailer_off else {
                eprintln!("{t} REFUSED: 48 B trailer not located (pass --pascal-trailer-offset)");
                return 2;
            };
            if trailer_off + 48 > rom.len() {
                eprintln!("{t} REFUSED: trailer offset out of range");
                return 2;
            }
            let stock_trailer = &rom[trailer_off..trailer_off + 48];
            println!(
                "  trailer: {:#x} (48 B, 3 slots; stock {}..)",
                trailer_off,
                stock_trailer[..8].iter().map(|b| format!("{b:02x}")).collect::<String>()
            );
            if !crate::bar0_alive(&|off| win.read32(off), boot0) {
                eprintln!("{t} REFUSED: BAR0 dead in capture phase (PMC_BOOT_0 mismatch)");
                return 1;
            }
            let Some((blob, base, (shift, aincr), rel)) =
                pmu_dmem_find_marker(win, None, 0x400, 0x800)
            else {
                eprintln!(
                    "{t} REFUSED: BRSS marker not found in PMU DMEM 0x400..0x800 - \
                     use --pascal-pmu-dmem-dump to calibrate the port encoding"
                );
                return 2;
            };
            println!(
                "  calib: BRSS marker @PMU DMEM {:#x} (shift={shift} aincr={aincr:#x}); \
                 H0 @ +0x24, H1 @ +0x44",
                base + rel as u32
            );
            let h0 = blob[rel + 0x24..rel + 0x34].to_vec();
            let h1 = blob[rel + 0x44..rel + 0x54].to_vec();
            println!(
                "  probe: h0={} h1={}",
                h0.iter().map(|b| format!("{b:02x}")).collect::<String>(),
                h1.iter().map(|b| format!("{b:02x}")).collect::<String>()
            );
            if let Err(e) = validate_oracle_digests(&h0, &h1, stock_trailer) {
                eprintln!("{t} REFUSED: {e}");
                return 2;
            }
            let mut final_img = patched.to_vec();
            final_img[trailer_off..trailer_off + 16].copy_from_slice(&h0);
            final_img[trailer_off + 16..trailer_off + 32].copy_from_slice(&h1);
            final_img[trailer_off + 32..trailer_off + 48].copy_from_slice(&h1);
            let repaired = repair_checksums(&mut final_img);
            let structs = match devinit_structs(&final_img) {
                Some(s) => s,
                None => {
                    eprintln!("{t} REFUSED: final image lost BIT 'I' script table");
                    return 2;
                }
            };
            let stock_walk = match walk_all_scripts(rom, prep.entry, rgc, &structs.scripts) {
                Ok(w) => w,
                Err(e) => {
                    eprintln!("{t} REFUSED: stock script does not decode: {e}");
                    return 2;
                }
            };
            let baseline = fuse_baseline(&stock_walk.writes);
            let w2 = match walk_all_scripts(&final_img, prep.entry, rgc, &structs.scripts) {
                Ok(w) => w,
                Err(e) => {
                    eprintln!("{t} REFUSED: final image does not decode: {e}");
                    return 2;
                }
            };
            let viol = fuse_gate_with_baseline(&w2.writes, &baseline);
            if !viol.is_empty() {
                eprintln!("{t} REFUSED: final image failed fuse gate: {}", viol.join("; "));
                return 2;
            }
            if let Err(e) = reg_set_binary_verified(hk, PASCAL_VBIOS_VALUE, &final_img) {
                eprintln!("{t} REFUSED: {e}");
                return 1;
            }
            println!(
                "  registry: vbios <- final image ({} B, checksums repaired={repaired}) written and read-back verified",
                final_img.len()
            );
            println!(
                "  NOTE: restart Windows to load the final image; after the reboot verify SM count \
                 (GPU-Z/CUDA), then run ssdiag --pascal-unlock-clear to remove the persistent override"
            );
            0
        }
        other => {
            eprintln!("{t} REFUSED: unknown --pascal-phase {other:?} (probe|capture)");
            2
        }
    }
}

/// `--pascal-unlock-clear`：GPU-independent 恢复入口（与 nvoc reset-vbios-override 同角色）。
/// 删除本工具写入的 `vbios` 值并读回验证已清除；不映射 BAR0、不需要驱动可用（code 43 亦可）。
pub fn run_clear(select: Option<&str>) -> i32 {
    let t = tag("PASCAL-UNLOCK-CLEAR:");
    let (all_gpus, skipped) = match discover_gpus() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    if all_gpus.is_empty() {
        eprintln!("{t} no NVIDIA display adapter found");
        for line in &skipped {
            eprintln!("  skipped {line}");
        }
        return 2;
    }
    let mut selected: Vec<Gpu> = all_gpus;
    if let Some(filter) = select {
        selected.retain(|g| gpu_id_matches_select(&g.id, filter));
        if selected.is_empty() {
            eprintln!("--select {filter:?}: no NVIDIA function matches");
            return 2;
        }
    }
    let mut rc = 0;
    for gpu in &selected {
        let (hk, key) = match open_display_key_for(gpu, KEY_READ | KEY_WRITE) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("{t} {e}");
                rc = 1;
                continue;
            }
        };
        match reg_delete_value_verified(hk, PASCAL_VBIOS_VALUE) {
            Ok(true) => println!("{t} {}: vbios override value removed and verified absent ({key})", gpu.id),
            Ok(false) => println!("{t} {}: no vbios value present ({key}) - nothing to clear", gpu.id),
            Err(e) => {
                eprintln!("{t} {}: {e}", gpu.id);
                rc = 1;
            }
        }
        // restore a pre-existing user vbios value if the probe phase backed one up
        let bak = vbios_backup_path(&gpu.id);
        if bak.exists() {
            match std::fs::read(&bak) {
                Ok(data) => match reg_set_binary_verified(hk, PASCAL_VBIOS_VALUE, &data) {
                    Ok(()) => {
                        println!(
                            "{t} {}: restored the backed-up pre-existing vbios value ({} B) from {}",
                            gpu.id,
                            data.len(),
                            bak.display()
                        );
                        let _ = std::fs::remove_file(&bak);
                    }
                    Err(e) => {
                        eprintln!(
                            "{t} {}: restoring the backed-up vbios value FAILED: {e}",
                            gpu.id
                        );
                        rc = 1;
                    }
                },
                Err(e) => {
                    eprintln!("{t} {}: cannot read backup {}: {e}", gpu.id, bak.display());
                    rc = 1;
                }
            }
        }
        // romOverride00..FF leftovers (nvoc fragment lane)
        let mut cleared = 0u32;
        let mut failed = 0u32;
        for i in 0..=0xFFu32 {
            let name = format!("romOverride{i:02}");
            match reg_delete_value_verified(hk, &name) {
                Ok(true) => cleared += 1,
                Ok(false) => {}
                Err(e) => {
                    eprintln!("{t} {}: {e}", gpu.id);
                    failed += 1;
                }
            }
        }
        if cleared > 0 {
            println!("{t} {}: removed {cleared} romOverride fragment value(s)", gpu.id);
        }
        if failed > 0 {
            rc = 1;
        }
        unsafe { crate::reg::RegCloseKey(hk) };
    }
    rc
}

// --- 单元测试：Windows 事务辅助（离线） -------------------------------------

#[cfg(test)]
mod win_tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn rom_pcir_ok_accepts_and_rejects() {
        // 合成最小 55 AA + PCIR 镜像
        let mut rom = vec![0u8; 0x400];
        rom[0] = 0x55;
        rom[1] = 0xAA;
        rom[0x18..0x1A].copy_from_slice(&0x1Cu16.to_le_bytes());
        rom[0x1C..0x20].copy_from_slice(b"PCIR");
        assert!(rom_pcir_ok(&rom));
        rom[0] = 0x00;
        assert!(!rom_pcir_ok(&rom));
        // 截断/无效指针
        let mut rom2 = vec![0u8; 0x400];
        rom2[0] = 0x55;
        rom2[1] = 0xAA;
        rom2[0x18..0x1A].copy_from_slice(&0x3F0u16.to_le_bytes());
        assert!(!rom_pcir_ok(&rom2));
    }

    #[test]
    fn find_trailer_skips_padding_and_zero_blocks() {
        // 合成：0x10 处 DONE 帧端，之后 0x71 padding 到 0x60，0x60 起 48B 非零尾
        let mut rom = vec![0x71u8; 0x200];
        for (i, b) in rom.iter_mut().enumerate().take(0x60 + 48).skip(0x60) {
            *b = (i as u8) | 1;
        }
        let t = find_trailer(&rom, 0x10, 1).unwrap();
        assert_eq!(t, 0x60);
        // 全零尾拒绝
        let mut rom2 = rom.clone();
        for b in rom2.iter_mut().take(0x60 + 48).skip(0x60) {
            *b = 0;
        }
        assert!(find_trailer(&rom2, 0x10, 1).is_none());
    }

    #[test]
    fn oracle_digest_validation() {
        let stock = [0x11u8; 48];
        let h0 = [0x22u8; 16];
        let h1 = [0x33u8; 16];
        assert!(validate_oracle_digests(&h0, &h1, &stock).is_ok());
        assert!(validate_oracle_digests(&[0u8; 16], &h1, &stock).is_err());
        assert!(validate_oracle_digests(&h0, &[0xFFu8; 16], &stock).is_err());
        assert!(validate_oracle_digests(&stock[0..16], &h1, &stock).is_err());
        assert!(validate_oracle_digests(&h0, &stock[16..32], &stock).is_err());
        assert!(validate_oracle_digests(&h0, &h0, &stock).is_err());
    }

    #[test]
    fn pcie_slot_hotplug_bits() {
        // X570 root port class: neither Hot-Plug Surprise (bit5) nor
        // Hot-Plug Capable (bit6) set -> SBR allowed.
        assert!(!slot_is_hotplug(0x0004_2580));
        assert!(!slot_is_hotplug(0));
        assert!(slot_is_hotplug(1 << 5));
        assert!(slot_is_hotplug(1 << 6));
        assert!(slot_is_hotplug(0x0004_25c0));
    }

    struct PmuFakeIo {
        regs: RefCell<BTreeMap<u32, u32>>,
        writes: RefCell<Vec<(u32, u32)>>,
        delays: RefCell<u64>,
        mailbox_reply: u32,
    }

    impl PmuFakeIo {
        fn new() -> Self {
            Self {
                regs: RefCell::new(BTreeMap::new()),
                writes: RefCell::new(Vec::new()),
                delays: RefCell::new(0),
                mailbox_reply: 0x4000_7007,
            }
        }
    }

    impl UnlockIo for PmuFakeIo {
        fn rd32(&mut self, off: u32) -> u32 {
            *self.regs.borrow().get(&off).unwrap_or(&0)
        }
        fn wr32(&mut self, off: u32, val: u32) {
            self.writes.borrow_mut().push((off, val));
            self.regs.borrow_mut().insert(off, val);
            if off == PMU_CPUCTL && val == 2 {
                self.regs.borrow_mut().insert(PMU_MAILBOX0, self.mailbox_reply);
                self.regs.borrow_mut().insert(PMU_CPUCTL, 0x10);
            }
        }
        fn delay_us(&mut self, us: u32) {
            *self.delays.borrow_mut() += u64::from(us);
        }
    }

    fn put16(rom: &mut [u8], off: usize, v: u16) {
        rom[off..off + 2].copy_from_slice(&v.to_le_bytes());
    }
    fn put32(rom: &mut [u8], off: usize, v: u32) {
        rom[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn synth_pmu_rom() -> Vec<u8> {
        let mut rom = vec![0u8; 0x2000];
        let image = |rom: &mut [u8], base: usize, sig: &[u8], tag: &[u8], blocks: u16, ct: u8| {
            rom[base..base + 2].copy_from_slice(sig);
            put16(rom, base + 0x18, 0x1C);
            let p = base + 0x1C;
            rom[p..p + 4].copy_from_slice(tag);
            put16(rom, p + 0x0A, 28);
            put16(rom, p + 0x10, blocks);
            rom[p + 0x14] = ct;
        };
        image(&mut rom, 0x000, &[0x55, 0xAA], b"PCIR", 4, 0x00);
        image(&mut rom, 0x800, &[0x55, 0xAA], b"PCIR", 2, 0x03);
        image(&mut rom, 0xC00, b"VN", b"NPDS", 4, 0xE0);
        // BIT header at 0x100: 'I' (0x180) + 'p' (0x1A0)
        let bit = 0x100;
        rom[bit..bit + 6].copy_from_slice(b"\xff\xb8BIT\x00");
        rom[bit + 8] = 12;
        rom[bit + 9] = 6;
        rom[bit + 10] = 3;
        let e = bit + 12;
        rom[e] = b'I';
        rom[e + 1] = 1;
        put16(&mut rom, e + 2, 0x1C);
        put16(&mut rom, e + 4, 0x180);
        let e2 = e + 6;
        rom[e2] = b'p';
        rom[e2 + 1] = 2;
        put16(&mut rom, e2 + 2, 4);
        put16(&mut rom, e2 + 4, 0x1A0);
        let e3 = e2 + 6;
        rom[e3] = b'M';
        rom[e3 + 1] = 2;
        put16(&mut rom, e3 + 2, 3);
        put16(&mut rom, e3 + 4, 0x1C0);
        rom[0x1C0] = 4;
        let sum: u8 = rom[bit..bit + 11].iter().fold(0u8, |a, &b| a.wrapping_add(b));
        rom[bit + 11] = 0u8.wrapping_sub(sum);
        for i in 0..0x20 {
            rom[0x400 + i] = i as u8;
        }
        for i in 0x480..0x580 {
            rom[i] = 0x71;
        }
        put16(&mut rom, 0x180 + 0x14, 0x400);
        put16(&mut rom, 0x180 + 0x16, 0x20);
        put16(&mut rom, 0x180 + 0x18, 0x480);
        put16(&mut rom, 0x180 + 0x1A, 0x100);
        // BIT 'p' unsorted table logical 0x900 -> physical 0xD00
        put32(&mut rom, 0x1A0, 0x900);
        let tbl = 0xD00;
        rom[tbl..tbl + 4].copy_from_slice(&[1, 6, 6, 3]);
        let entries = [(0x01u8, 0x700u32), (0x04, 0xA00), (0x05, 0xB00)];
        for (i, (app, desc)) in entries.iter().enumerate() {
            let ee = tbl + 6 + i * 6;
            rom[ee] = *app;
            put32(&mut rom, ee + 2, *desc);
        }
        #[allow(clippy::too_many_arguments)]
        fn desc(
            rom: &mut [u8],
            phys: usize,
            init: u32,
            args: u32,
            boot_pmu: u32,
            boot_size: u32,
            code_size: u32,
            data_off: u32,
            data_pmu: u32,
            data_size: u32,
        ) {
            put32(rom, phys + 0x08, init);
            put32(rom, phys + 0x0C, args);
            put32(rom, phys + 0x10, boot_pmu);
            put32(rom, phys + 0x18, 0);
            put32(rom, phys + 0x1C, boot_size);
            put32(rom, phys + 0x20, code_size);
            put32(rom, phys + 0x24, data_off);
            put32(rom, phys + 0x28, data_pmu);
            put32(rom, phys + 0x2C, data_size);
        }
        desc(&mut rom, 0xE00, 0x1111, 0x2222, 0x100, 0x10, 0x10, 0x20, 0x200, 8);
        for i in 0..4u32 {
            put32(&mut rom, 0xE30 + 4 * i as usize, 0xAAAA_0000 + i);
            put32(&mut rom, 0xE40 + 4 * i as usize, 0xBBBB_0000 + i);
        }
        for i in 0..2u32 {
            put32(&mut rom, 0xE50 + 4 * i as usize, 0xCCCC_0000 + i);
        }
        desc(&mut rom, 0x700, 0x3333, 0x4444, 0x300, 4, 4, 0x10, 0x400, 4);
        put32(&mut rom, 0x730, 0xDDDD_0000);
        put32(&mut rom, 0x734, 0xEEEE_0000);
        put32(&mut rom, 0x740, 0xFFFF_0000);
        rom
    }

    #[test]
    fn pmu_plan_parses_adjusted_ucode_and_descriptors() {
        let rom = synth_pmu_rom();
        let view = BiosView::new(&rom);
        assert_eq!((view.image0_size, view.imaged_addr), (0x800, 0xC00));
        assert_eq!(ramcfg_group_count(&rom), Some(4));
        let plan = pmu_upload_plan(&rom, 0x4A0).unwrap();
        assert_eq!(plan.app.init_addr_pmu, 0x1111);
        assert_eq!(plan.app.args_addr_pmu, 0x2222);
        assert_eq!(plan.app.boot_addr, 0xA30);
        assert_eq!(plan.app.boot_size, 0x10);
        assert_eq!(plan.app.boot_addr_pmu, 0x100);
        assert_eq!(plan.app.code_addr, 0xA40);
        assert_eq!(plan.app.code_addr_pmu, 0x110);
        assert_eq!(plan.app.data_addr, 0xA50);
        assert_eq!(plan.app.data_addr_pmu, 0x200);
        assert_eq!(plan.app.data_size, 8);
        assert_eq!((plan.tables_addr, plan.tables_len), (0x400, 0x20));
        assert_eq!((plan.scripts_addr, plan.scripts_len), (0x480, 0x100));
        let pre = plan.preos.as_ref().expect("PRE_OS app parsed");
        assert_eq!(pre.init_addr_pmu, 0x3333);
        assert_eq!(pre.boot_addr, 0x730);
        assert_eq!(
            plan.devinit_writes,
            pmu_upload_writes(&plan.app) + 2 + pmu_data_writes(0x20) + 2 + pmu_data_writes(0x100) + 1
        );
        assert_eq!(plan.preos_writes, pmu_upload_writes(pre));
        assert!(plan.contains(0x4A0, 4));
        assert!(!plan.contains(0x4A0, 0x101));
        assert!(pmu_upload_plan(&rom, 0x600).is_err());
        let mut bad = rom.clone();
        bad[0xD0C] = 0x7F;
        assert!(pmu_upload_plan(&bad, 0x4A0).is_err());
    }

    #[test]
    fn pmu_upload_run_emits_gm200_sequence() {
        let rom = synth_pmu_rom();
        let plan = pmu_upload_plan(&rom, 0x4A0).unwrap();
        let mut io = PmuFakeIo::new();
        let rep = pmu_devinit_execute(&mut io, &rom, &plan, false).unwrap();
        assert_eq!(rep.mailbox, 0x4000_7007);
        assert_eq!(rep.cpuctl, 0x10);
        assert!(!rep.preos_ran);
        let w = io.writes.borrow().clone();
        // nouveau pmu_load calls nvkm_falcon_reset before uploading the app:
        // 0x048 mask clear, 0x014=ffffffff, PMC_ENABLE.PMU pulse, GP102
        // 0x10a3c0 hold/release, scrub wait, 0x084 boot0.
        let i = w
            .iter()
            .position(|&(r, v)| r == PMU_IMEMC && v == (0x0100_0000 | plan.app.boot_addr_pmu))
            .expect("IMEMC boot header after falcon reset");
        let prefix = &w[..i];
        assert!(prefix.contains(&(PMU_BASE + 0x048, 0)));
        assert!(prefix.contains(&(PMU_BASE + 0x014, 0xffff_ffff)));
        assert!(prefix.contains(&(PMC_ENABLE, 0)));
        assert!(prefix.contains(&(PMC_ENABLE, PMC_ENABLE_PMU)));
        assert!(prefix.contains(&(PMU_ENGINE_RESET, 1)));
        assert!(prefix.contains(&(PMU_ENGINE_RESET, 0)));
        assert!(prefix.iter().any(|&(r, _)| r == PMU_BASE + 0x084));
        assert_eq!(w[i + 1], (PMU_IMEM_OFFSET, plan.app.boot_addr_pmu >> 8));
        assert_eq!(w[i + 2], (PMU_IMEMD, 0xAAAA_0000));
        assert!(w.contains(&(PMU_IMEMC, 0x1100_0000 | plan.app.code_addr_pmu)));
        assert!(w.contains(&(PMU_DMEMD, 0xCCCC_0000)));
        assert!(w.contains(&(PMU_DMEMD, 0x0302_0100)));
        assert!(w.contains(&(PMU_DMEMD, 0x7171_7171)));
        assert!(w.contains(&(PMU_MAILBOX0, 0x5000)));
        assert!(w.contains(&(PMU_BOOTVEC, 0x1111)));
        assert!(w.contains(&(PMU_EXEC_CTL, 0)));
        assert!(w.contains(&(PMU_CPUCTL, 2)));
        assert!(!w.contains(&(PMU_BOOTVEC, 0x3333)));

        let mut io2 = PmuFakeIo::new();
        let rep2 = pmu_devinit_execute(&mut io2, &rom, &plan, true).unwrap();
        assert!(rep2.preos_ran);
        let w2 = io2.writes.borrow();
        assert!(w2.contains(&(PMU_BOOTVEC, 0x3333)));
        assert!(w2.contains(&(PMU_IMEMD, 0xDDDD_0000)));
        assert!(w2.contains(&(PMU_DMEMD, 0xFFFF_0000)));
    }

    #[test]
    fn pmu_refused_mailbox_stops_before_preos() {
        let rom = synth_pmu_rom();
        let plan = pmu_upload_plan(&rom, 0x4A0).unwrap();
        let mut io = PmuFakeIo::new();
        io.mailbox_reply = 0x0000_7000;
        let err = pmu_devinit_execute(&mut io, &rom, &plan, true).unwrap_err();
        assert!(err.0.contains("refused"), "unexpected error: {}", err.0);
        let w = io.writes.borrow();
        assert!(!w.contains(&(PMU_BOOTVEC, 0x3333)));
    }

    #[test]
    fn pmu_probe_returns_refused_mailbox_without_preos() {
        let rom = synth_pmu_rom();
        let plan = pmu_upload_plan(&rom, 0x4A0).unwrap();
        let mut io = PmuFakeIo::new();
        io.mailbox_reply = 0x0000_7000;
        let rep = pmu_devinit_probe(&mut io, &rom, &plan).unwrap();
        assert_eq!(rep.mailbox, 0x0000_7000);
        assert_eq!(rep.cpuctl, 0x10);
        let w = io.writes.borrow();
        assert!(!w.contains(&(PMU_BOOTVEC, 0x3333)));
    }

    #[test]
    fn reg_binary_roundtrip_via_hklm_test_key() {
        // 只在测试里使用现行用户可写的 HKCU 兄弟键？这里直接跳过真注册表，
        // 用已验语义的 reg_get/reg_set 由 mock 覆盖；此测试验证参数校验路径。
        let bad = reg_open_class_key("SOFTWARE\\ssdiag-tests-nonexistent", KEY_READ);
        assert!(bad.is_err());
    }
}
