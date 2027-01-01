//! Opt-in volatile PCI Device ID swap for Turing cards (`TU116/TU117` and
//! `TU10x`), pure logic with no UEFI calls. Host-tested via
//! `sim/tests/devid.rs` with the `#[path]` include pattern.
//!
//! Layer and preconditions (from Cyridd/cmpunlocker
//! `windows/efi-rust/core/src/gen3.rs` behavior, independent GPL-2.0-only
//! implementation):
//! - `OPT_PCIE_DEVIDA` (`0x0214d8`), `OPT_PCIE_DEVIDB` (`0x02156c`) and
//!   `OPT_DEVID_SW_OVERRIDE_DIS` (`0x021584`) are ordinary fuse-shadow
//!   registers in the 960-word `0x021100..0x021ffc` window.
//! - They are writable from the host only after the Row-0/1 re-sense
//!   (`DEBUGCTRL.SENSE_ZERO=0x20` + `FUSE_CTRL=3`) clears the silicon
//!   `DISABLE_SW_OVERRIDE` latch and `EN_SW_OVERRIDE=1` is set.
//! - The stage never writes `FUSE_WDATA`, never issues `CMD_WRITE`, and
//!   touches no PLM gate. `DEBUGCTRL_PLM` (0x0210e0) is required for the
//!   re-sense; `FUSE_OPT_PLM` (0x0210fc) is stock-open on Turing and is
//!   checked at preflight.
//! - Writing `DEVIDA` immediately updates hardware `NV_XVE_ID` (0x088000)
//!   and PCI config space offset 0x00. `DEVID_SW_OVERRIDE_DIS` must be
//!   cleared to 0 before changing `DEVIDA/B` (leaving it 1 makes NVIDIA RM
//!   fail init with `0x31:0x40:3071`). `DEVIDB` is the secondary ID slot;
//!   the proven consumer convention is `DEVIDB = DEVIDA + 0x40`.
//! - The override is volatile: it lives in the fuse-shadow override state
//!   and disappears on power loss. It is not an OTP/VBIOS edit.
//!
//! Auto target selection covers the three CMP mining SKUs, keyed by (device
//! ID, die) and, for 30HX/50HX, by active SM count + usable VRAM:
//! - CMP 40HX (`10de:1f0b`, TU106, 8 GiB): 36+ active SMs -> `1f07/1f47`
//!   (RTX 2070), below -> `1f06/1f46` (RTX 2060 SUPER);
//! - CMP 30HX (`10de:2189`, TU116, 6 GiB): 24 active SMs -> `2182/21c2`
//!   (GTX 1660 Ti), 22 active SMs -> `21c4/2204` (GTX 1660 SUPER);
//! - CMP 50HX (`10de:1e09`, TU102, 10 GiB): 68+ active SMs (e.g. the
//!   reported 70/72 SM two-pass unlock) -> `1e07/1e47` (RTX 2080 Ti Rev. A);
//!   the 56-SM stock shape has no consumer TU102 equivalent and refuses.
//! The 40HX mapping is upstream hardware-validated; the 30HX/50HX mappings
//! are SM/VRAM-matched candidates pending first field validation (the core
//! still enforces XVE_ID/config == selected A and rolls back on mismatch).
//! Other Turing cards (including retail 16/20-series) must pass an explicit
//! pair (research use): `devid_swap = 0xXXXX` implies `B = A + 0x40`;
//! `devid_swap = 0xXXXX/0xYYYY` sets both IDs verbatim.
#![allow(dead_code)]

pub const FUSE_SHADOW_START: u32 = 0x0002_1100;
pub const FUSE_SHADOW_COUNT: usize = (0x0002_2000usize - FUSE_SHADOW_START as usize) / 4;

pub const FUSE_CTRL: u32 = 0x0002_1000;
pub const FUSE_WDATA: u32 = 0x0002_100c;
pub const FUSE_EN_SW_OVERRIDE: u32 = 0x0002_1040;
pub const FUSE_DEBUGCTRL: u32 = 0x0002_1060;
pub const FUSE_OPT_PLM: u32 = 0x0002_10fc;
pub const FUSE_DEBUGCTRL_PLM: u32 = 0x0002_10e0;

pub const FUSE_OPT_PCIE_DEVIDA: u32 = 0x0002_14d8;
pub const FUSE_OPT_PCIE_DEVIDB: u32 = 0x0002_156c;
pub const FUSE_OPT_DEVID_SW_OVR_DIS: u32 = 0x0002_1584;
pub const FUSE_STATUS_OPT_TPC_GPC0: u32 = 0x0002_1c38;
pub const FB_SIZE_MIB: u32 = 0x0011_83a4;
pub const LOCAL_MEMORY_RANGE: u32 = 0x0010_0ce0;

pub const XVE_ID: u32 = 0x0008_8000;
pub const XVE_REV_ID: u32 = 0x0008_8008;

pub const NVIDIA_VENDOR: u16 = 0x10de;
pub const CMP30_DEVICE_ID: u16 = 0x2189;
pub const CMP40_DEVICE_ID: u16 = 0x1f0b;
pub const CMP50_DEVICE_ID: u16 = 0x1e09;
pub const TU106_DEVIDA_RTX2060S: u16 = 0x1f06;
pub const TU106_DEVIDA_RTX2070: u16 = 0x1f07;
pub const TU116_DEVIDA_GTX1660TI: u16 = 0x2182;
pub const TU116_DEVIDA_GTX1660S: u16 = 0x21c4;
pub const TU102_DEVIDA_RTX2080TI: u16 = 0x1e07;
pub const DEVIDB_DELTA: u16 = 0x40;

pub const DIE_TU102: u32 = 0x162;
pub const DIE_TU104: u32 = 0x164;
pub const DIE_TU106: u32 = 0x166;
pub const DIE_TU116: u32 = 0x168;
pub const DIE_TU117: u32 = 0x167;

pub const TU106_TPC_PER_GPC: u32 = 6;
pub const TU106_GPC_COUNT: usize = 3;
const TU106_TPC_MASK: u32 = (1 << TU106_TPC_PER_GPC) - 1;

pub const CMP30_VRAM_MIB: u32 = 6144;
pub const CMP50_VRAM_MIB: u32 = 10240;
pub const CMP50_MIN_AUTO_SMS: u32 = 68;

pub const FUSE_DEBUGCTRL_SENSE_ZERO: u32 = 0x20;
pub const FUSE_CTRL_CMD_SENSE_CTRL: u32 = 3;
pub const FUSE_CTRL_CMD_MASK: u32 = 3;
pub const FUSE_CTRL_STATE_MASK: u32 = 0x1f << 16;
pub const FUSE_CTRL_STATE_IDLE: u32 = 4 << 16;

// Turing die IDs accepted by the preflight (`PMC_BOOT_0[31:20]`):
// TU102, TU104, TU106, TU116, TU117. GA10x/Ada are refused: their fuse
// shadow/resense path is a different controller and this stage is not
// validated there.
const TURING_DIE_IDS: [u32; 5] = [0x162, 0x164, 0x166, 0x168, 0x167];

pub fn poison(v: u32) -> bool {
    (v & 0xffff_0000) == 0xbadf_0000
}

pub fn bad(v: u32) -> bool {
    v == u32::MAX || poison(v)
}

pub fn gate_open(v: u32) -> bool {
    !poison(v) && (v & 0x10) != 0
}

pub fn supported_die(die_id: u32) -> bool {
    TURING_DIE_IDS.contains(&die_id)
}

/// `(GPC count, TPCs per GPC)` for each supported Turing die.
pub fn topology(die_id: u32) -> Option<(u32, u32)> {
    match die_id {
        DIE_TU102 => Some((6, 6)),
        DIE_TU104 => Some((6, 4)),
        DIE_TU106 => Some((3, 6)),
        DIE_TU116 => Some((3, 4)),
        DIE_TU117 => Some((2, 4)),
        _ => None,
    }
}

/// Whether `devid_swap=auto` knows this exact (device ID, die) CMP pair.
/// Used for the preflight refusal before any Row-0/1 re-sense write.
pub fn auto_candidate(orig_devid: u16, die_id: u32) -> bool {
    matches!(
        (orig_devid, die_id),
        (CMP30_DEVICE_ID, DIE_TU116) | (CMP40_DEVICE_ID, DIE_TU106) | (CMP50_DEVICE_ID, DIE_TU102)
    )
}

pub fn auto_devid_supported(orig_devid: u16) -> bool {
    matches!(
        orig_devid,
        CMP30_DEVICE_ID | CMP40_DEVICE_ID | CMP50_DEVICE_ID
    )
}

pub fn is_devid_shadow(offset: u32) -> bool {
    matches!(
        offset,
        FUSE_OPT_PCIE_DEVIDA | FUSE_OPT_PCIE_DEVIDB | FUSE_OPT_DEVID_SW_OVR_DIS
    )
}

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Config {
    /// CMP 30HX/40HX/50HX mapping keyed by device ID, die, active SM count
    /// and (for 30HX/50HX) usable VRAM. Any other device is refused before
    /// the Row-0/1 re-sense with zero writes.
    Auto,
    /// Explicit research target. `b` is usually `a + 0x40` but may be set
    /// independently for research.
    Explicit { a: u16, b: u16 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Pair {
    pub a: u16,
    pub b: u16,
}

impl Pair {
    pub const fn from_a(a: u16) -> Option<Self> {
        match a.checked_add(DEVIDB_DELTA) {
            Some(b) if valid_id(a) && valid_id(b) => Some(Self { a, b }),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfigError {
    InvalidSyntax,
    InvalidId,
    PairOverflow,
}

fn trim_ascii(mut s: &[u8]) -> &[u8] {
    while let Some((&b, rest)) = s.split_first() {
        if b.is_ascii_whitespace() {
            s = rest;
        } else {
            break;
        }
    }
    while let Some((&b, rest)) = s.split_last() {
        if b.is_ascii_whitespace() {
            s = rest;
        } else {
            break;
        }
    }
    s
}

fn eq_ci(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(&x, &y)| x.eq_ignore_ascii_case(&y))
}

const fn valid_id(id: u16) -> bool {
    id != 0 && id != 0xffff
}

fn parse_u16_number(token: &[u8]) -> Option<u16> {
    let token = trim_ascii(token);
    if token.is_empty() {
        return None;
    }
    let (radix, digits) = if token.len() >= 2
        && token[0] == b'0'
        && (token[1] == b'x' || token[1] == b'X')
    {
        (16u32, &token[2..])
    } else {
        (10u32, token)
    };
    if digits.is_empty() {
        return None;
    }
    let mut value = 0u32;
    for &b in digits {
        let d = match b {
            b'0'..=b'9' => u32::from(b - b'0'),
            b'a'..=b'f' if radix == 16 => u32::from(b - b'a') + 10,
            b'A'..=b'F' if radix == 16 => u32::from(b - b'A') + 10,
            _ => return None,
        };
        if d >= radix {
            return None;
        }
        value = value.checked_mul(radix)?.checked_add(d)?;
        if value > u32::from(u16::MAX) {
            return None;
        }
    }
    Some(value as u16)
}

/// Parse `devid_swap` / `\tx-devid-swap.txt`:
/// - empty or `auto` -> [`Config::Auto`]
/// - `0xXXXX` (or decimal) -> explicit `A`, `B = A + 0x40`
/// - `0xXXXX/0xYYYY` -> explicit pair (both IDs literal)
/// Comments (`#` at line start) and blank lines are ignored. A single
/// non-comment token is accepted; multiple tokens are refused.
pub fn parse_config(raw: &[u8]) -> Result<Config, ConfigError> {
    let raw = raw.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(raw);
    let mut token: Option<&[u8]> = None;
    let mut start = 0usize;
    for i in 0..=raw.len() {
        if i == raw.len() || raw[i] == b'\n' {
            let line = trim_ascii(&raw[start..i]);
            if !line.is_empty() && line[0] != b'#' {
                if token.is_some() {
                    return Err(ConfigError::InvalidSyntax);
                }
                token = Some(line);
            }
            start = i + 1;
        }
    }
    let Some(token) = token else {
        return Ok(Config::Auto);
    };
    if eq_ci(token, b"auto") {
        return Ok(Config::Auto);
    }
    let slash = token.iter().position(|&b| b == b'/');
    match slash {
        None => {
            let a = parse_u16_number(token).ok_or(ConfigError::InvalidId)?;
            if !valid_id(a) {
                return Err(ConfigError::InvalidId);
            }
            let b = a.checked_add(DEVIDB_DELTA).ok_or(ConfigError::PairOverflow)?;
            if !valid_id(b) {
                return Err(ConfigError::PairOverflow);
            }
            Ok(Config::Explicit { a, b })
        }
        Some(pos) => {
            let right = &token[pos + 1..];
            if right.contains(&b'/') {
                return Err(ConfigError::InvalidSyntax);
            }
            let a = parse_u16_number(&token[..pos]).ok_or(ConfigError::InvalidId)?;
            let b = parse_u16_number(right).ok_or(ConfigError::InvalidId)?;
            if !valid_id(a) || !valid_id(b) {
                return Err(ConfigError::InvalidId);
            }
            Ok(Config::Explicit { a, b })
        }
    }
}

/// Resolve the target pair.
///
/// `Auto` supports only the three exact CMP `(device ID, die)` pairs:
/// - CMP 40HX `1f0b` / TU106: 36+ active SMs -> RTX 2070 (`1f07/1f47`),
///   else RTX 2060 SUPER (`1f06/1f46`) (upstream-validated baseline);
/// - CMP 30HX `2189` / TU116: usable VRAM must be 6144 MiB; 24 SMs ->
///   GTX 1660 Ti (`2182/21c2`), 22 SMs -> GTX 1660 SUPER (`21c4/2204`);
/// - CMP 50HX `1e09` / TU102: usable VRAM must be 10240 MiB; 68+ active
///   SMs -> RTX 2080 Ti Rev. A (`1e07/1e47`); below 68 (stock 56) refuses.
///
/// Explicit targets are passed through unchanged for research.
pub fn resolve_target(
    config: Config,
    orig_devid: u16,
    die_id: u32,
    active_sms: u32,
    vram_mib: Option<u32>,
) -> Result<Pair, Error> {
    match config {
        Config::Explicit { a, b } => Ok(Pair { a, b }),
        Config::Auto => {
            let a = match (orig_devid, die_id) {
                (CMP40_DEVICE_ID, DIE_TU106) => {
                    if active_sms >= 36 {
                        TU106_DEVIDA_RTX2070
                    } else {
                        TU106_DEVIDA_RTX2060S
                    }
                }
                (CMP30_DEVICE_ID, DIE_TU116) => {
                    match vram_mib {
                        Some(CMP30_VRAM_MIB) => {}
                        None => return Err(Error::AutoVramUnreadable),
                        Some(_) => return Err(Error::AutoUnsupported),
                    }
                    if active_sms >= 24 {
                        TU116_DEVIDA_GTX1660TI
                    } else if active_sms >= 22 {
                        TU116_DEVIDA_GTX1660S
                    } else {
                        return Err(Error::AutoUnsupported);
                    }
                }
                (CMP50_DEVICE_ID, DIE_TU102) => {
                    match vram_mib {
                        Some(CMP50_VRAM_MIB) => {}
                        None => return Err(Error::AutoVramUnreadable),
                        Some(_) => return Err(Error::AutoUnsupported),
                    }
                    if active_sms >= CMP50_MIN_AUTO_SMS {
                        TU102_DEVIDA_RTX2080TI
                    } else {
                        return Err(Error::AutoUnsupported);
                    }
                }
                _ => return Err(Error::AutoUnsupported),
            };
            Pair::from_a(a).ok_or(Error::AutoUnsupported)
        }
    }
}

// ---------------------------------------------------------------------------
// IO trait / result types
// ---------------------------------------------------------------------------

pub trait Io {
    fn read32(&mut self, offset: u32) -> u32;
    fn write32(&mut self, offset: u32, value: u32);
    /// One GPU PCI config DWORD read (`0x00` identity at minimum).
    /// `u32::MAX` means unavailable.
    fn config_read(&mut self, offset: u8) -> u32;
    fn delay_us(&mut self, microseconds: u32);
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    UnsupportedDie,
    Preflight,
    WdataNonZero,
    SenseFailed,
    SenseTimeout,
    ShadowRestore,
    ShadowVerify,
    AutoUnsupported,
    AutoStatusUnreadable,
    AutoVramUnreadable,
    DevidWrite,
    DevidVerify,
    RollbackFailed,
    PostFlrVerify,
}

impl Error {
    pub const fn checkpoint(self) -> &'static str {
        match self {
            Error::UnsupportedDie => {
                "PMC_BOOT_0 die_id is not one of the supported Turing dies (TU102/TU104/TU106/TU116/TU117)"
            }
            Error::Preflight => {
                "preflight: DEBUGCTRL_PLM/FUSE_OPT_PLM open, FUSE_CTRL IDLE+CMD=0, DEBUGCTRL readable, FUSE_WDATA=0, NVIDIA config ID readable, DEVIDA/B/OVR_DIS shadows readable"
            }
            Error::WdataNonZero => {
                "FUSE_WDATA(0x02100c) nonzero - refusing (no OTP writes)"
            }
            Error::SenseFailed => "FUSE_CTRL read badf during CMD_SENSE_CTRL",
            Error::SenseTimeout => "FUSE_CTRL did not return to IDLE within 5000 polls",
            Error::ShadowRestore => {
                "non-DEVID fuse-shadow restore failed read-back verification"
            }
            Error::ShadowVerify => {
                "EN_SW_OVERRIDE did not read back 1 after the Row-0/1 re-sense"
            }
            Error::AutoUnsupported => {
                "devid_swap=auto supports CMP 40HX 1f0b (8 GiB), CMP 30HX 2189/6 GiB (22/24 SM), and CMP 50HX 1e09/10 GiB (>=68 SM); unsupported card, SM count, or VRAM - use explicit 0xXXXX or 0xXXXX/0xYYYY"
            }
            Error::AutoStatusUnreadable => {
                "auto target topology STATUS_OPT_TPC_GPC unreadable; cannot derive active SM count"
            }
            Error::AutoVramUnreadable => {
                "auto target usable VRAM unreadable (FB_SIZE_MIB and LOCAL_MEMORY_RANGE both invalid); cannot select 30HX/50HX target"
            }
            Error::DevidWrite => {
                "DEVIDA/DEVIDB/DEVID_SW_OVR_DIS shadow write read-back mismatch"
            }
            Error::DevidVerify => {
                "DEVIDA/B/OVR_DIS or NV_XVE_ID/PCI config 0x00 read-back mismatch after swap"
            }
            Error::RollbackFailed => {
                "DEVID shadow rollback failed read-back after a devid stage error"
            }
            Error::PostFlrVerify => {
                "post-FLR DEVID shadow/EN_SW/NV_XVE_ID/PCI config 0x00 mismatch"
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Report {
    pub result: Result<(), Error>,
    pub die_id: u32,
    pub orig_vendor: u16,
    pub orig_devid: u16,
    pub pre_ovr_dis: u32,
    pub pre_devid_a: u32,
    pub pre_devid_b: u32,
    pub target_a: u16,
    pub target_b: u16,
    pub active_sms: u32,
    pub vram_mib: u32,
    pub shadows_restored: u32,
    pub shadow_restore_failed: u32,
    pub en_sw: u32,
    pub devid_a_after: u32,
    pub devid_b_after: u32,
    pub ovr_dis_after: u32,
    pub xve_id: u32,
    pub xve_rev_id: u32,
    pub cfg_id: u32,
    pub devid_touched: bool,
    pub rollback_ok: Option<bool>,
    pub en_sw_error_restored: Option<bool>,
    pub wdata: u32,
}

const REPORT_INIT: Report = Report {
    result: Ok(()),
    die_id: 0,
    orig_vendor: 0,
    orig_devid: 0,
    pre_ovr_dis: 0,
    pre_devid_a: 0,
    pre_devid_b: 0,
    target_a: 0,
    target_b: 0,
    active_sms: 0,
    vram_mib: 0,
    shadows_restored: 0,
    shadow_restore_failed: 0,
    en_sw: 0,
    devid_a_after: 0,
    devid_b_after: 0,
    ovr_dis_after: 0,
    xve_id: 0,
    xve_rev_id: 0,
    cfg_id: 0,
    devid_touched: false,
    rollback_ok: None,
    en_sw_error_restored: None,
    wdata: 0,
};

/// Result handle returned to the loader for post-FLR verification and
/// rollback after the stage succeeds.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Applied {
    pub target: Pair,
    pub orig_devid: u16,
    pub pre_ovr_dis: u32,
    pub pre_devid_a: u32,
    pub pre_devid_b: u32,
}

impl Report {
    pub fn applied(&self) -> Option<Applied> {
        match self.result {
            Ok(()) => Some(Applied {
                target: Pair {
                    a: self.target_a,
                    b: self.target_b,
                },
                orig_devid: self.orig_devid,
                pre_ovr_dis: self.pre_ovr_dis,
                pre_devid_a: self.pre_devid_a,
                pre_devid_b: self.pre_devid_b,
            }),
            Err(_) => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Fuse command helper
// ---------------------------------------------------------------------------

fn fuse_sense_ctrl(io: &mut impl Io) -> Result<(), Error> {
    if io.read32(FUSE_WDATA) != 0 {
        return Err(Error::WdataNonZero);
    }
    io.write32(FUSE_CTRL, FUSE_CTRL_CMD_SENSE_CTRL);
    for i in 0..5000u32 {
        let ctrl = io.read32(FUSE_CTRL);
        if bad(ctrl) {
            io.write32(FUSE_CTRL, 0);
            return Err(Error::SenseFailed);
        }
        let idle = (ctrl & FUSE_CTRL_STATE_MASK) == FUSE_CTRL_STATE_IDLE
            && (ctrl & FUSE_CTRL_CMD_MASK) == 0;
        // Six-poll grace: never accept a stale pre-command IDLE read.
        if i >= 5 && idle {
            io.write32(FUSE_CTRL, 0);
            if io.read32(FUSE_WDATA) != 0 {
                return Err(Error::WdataNonZero);
            }
            return Ok(());
        }
        io.delay_us(10);
    }
    io.write32(FUSE_CTRL, 0);
    Err(Error::SenseTimeout)
}

/// Count active SMs from the per-GPC `STATUS_OPT_TPC_GPCn` fuse-status
/// words. The TPC mask width follows the die: TU102/TU106 use 6 bits,
/// TU104/TU116/TU117 use 4. On TU116 the high bits `[5:4]` read back as
/// hardwired ones and must be masked out (full GPC reads `0x30`).
pub fn active_sms(io: &mut impl Io, die_id: u32) -> Result<u32, Error> {
    let (gpc_count, tpc_per_gpc) = topology(die_id).ok_or(Error::UnsupportedDie)?;
    let mask = (1u32 << tpc_per_gpc) - 1;
    let mut active_tpcs = 0u32;
    for gpc in 0..gpc_count {
        let status = io.read32(FUSE_STATUS_OPT_TPC_GPC0 + gpc * 4);
        if bad(status) {
            return Err(Error::AutoStatusUnreadable);
        }
        active_tpcs += tpc_per_gpc - (status & mask).count_ones();
    }
    Ok(active_tpcs * 2)
}

/// Backwards-compatible TU106 helper (3 GPC x 6 TPC).
pub fn tu106_active_sms(io: &mut impl Io) -> Result<u32, Error> {
    active_sms(io, DIE_TU106)
}

/// Decode `NV_PFB_PRI_MMU_LOCAL_MEMORY_RANGE` the same way as
/// `reswin::decode_turing_local_memory_range`: `mag = [9:4]`,
/// `scale = [3:0]`, bytes = `mag << (scale + 20)`, 15/16 when ECC is on.
fn decode_local_memory_range(lmr: u32) -> Option<u32> {
    let mag = (lmr >> 4) & 0x3f;
    let scale = lmr & 0xf;
    let raw_bytes = (mag as u64) << (scale + 20);
    let bytes = if lmr & (1 << 30) != 0 {
        raw_bytes / 16 * 15
    } else {
        raw_bytes
    };
    let mib = (bytes >> 20) as u32;
    (256..=64 * 1024).contains(&mib).then_some(mib)
}

/// Usable VRAM in MiB for auto target selection. Prefer an accessible
/// `FB_SIZE_MIB`; on Turing PL0 it is normally PLM-locked, so fall back to
/// `LOCAL_MEMORY_RANGE`. `None` means neither source decoded plausibly.
pub fn usable_vram_mib(io: &mut impl Io) -> Option<u32> {
    let fb = io.read32(FB_SIZE_MIB);
    if !bad(fb) && (256..=(1 << 19)).contains(&fb) {
        return Some(fb);
    }
    let lmr = io.read32(LOCAL_MEMORY_RANGE);
    if bad(lmr) {
        return None;
    }
    decode_local_memory_range(lmr)
}

fn read_post(io: &mut impl Io, report: &mut Report) {
    report.devid_a_after = io.read32(FUSE_OPT_PCIE_DEVIDA);
    report.devid_b_after = io.read32(FUSE_OPT_PCIE_DEVIDB);
    report.ovr_dis_after = io.read32(FUSE_OPT_DEVID_SW_OVR_DIS);
    report.xve_id = io.read32(XVE_ID);
    report.xve_rev_id = io.read32(XVE_REV_ID);
    report.cfg_id = io.config_read(0);
}

/// Restore the three DEVID shadows captured before the stage. Writes
/// `OVR_DIS=0` first, then DEVIDA/B, then the original OVR_DIS value.
/// Every shadow is read back; when the restored DEVIDA fits 16 bits the
/// hardware mirror (`NV_XVE_ID` and PCI config 0x00) is also checked.
pub fn restore_pre(
    io: &mut impl Io,
    pre_ovr_dis: u32,
    pre_devid_a: u32,
    pre_devid_b: u32,
) -> bool {
    let mut ok = true;
    if io.read32(FUSE_OPT_DEVID_SW_OVR_DIS) != 0 {
        io.write32(FUSE_OPT_DEVID_SW_OVR_DIS, 0);
    }
    if io.read32(FUSE_OPT_DEVID_SW_OVR_DIS) != 0 {
        ok = false;
    }
    for (offset, want) in [
        (FUSE_OPT_PCIE_DEVIDA, pre_devid_a),
        (FUSE_OPT_PCIE_DEVIDB, pre_devid_b),
    ] {
        if io.read32(offset) != want {
            io.write32(offset, want);
        }
        if io.read32(offset) != want {
            ok = false;
        }
    }
    if io.read32(FUSE_OPT_DEVID_SW_OVR_DIS) != pre_ovr_dis {
        io.write32(FUSE_OPT_DEVID_SW_OVR_DIS, pre_ovr_dis);
    }
    if io.read32(FUSE_OPT_DEVID_SW_OVR_DIS) != pre_ovr_dis {
        ok = false;
    }
    if pre_devid_a <= u32::from(u16::MAX) {
        let want = (pre_devid_a << 16) | u32::from(NVIDIA_VENDOR);
        if io.read32(XVE_ID) != want || io.config_read(0) != want {
            ok = false;
        }
    }
    ok
}

// ---------------------------------------------------------------------------
// Stage
// ---------------------------------------------------------------------------

fn execute_body(
    io: &mut impl Io,
    shadows: &mut [u32; FUSE_SHADOW_COUNT],
    config: Config,
    report: &mut Report,
) -> Result<(), Error> {
    let boot0 = io.read32(0);
    let die_id = (boot0 >> 20) & 0xfff;
    report.die_id = die_id;
    if bad(boot0) || !supported_die(die_id) {
        return Err(Error::UnsupportedDie);
    }

    let ctrl = io.read32(FUSE_CTRL);
    let orig_dbg = io.read32(FUSE_DEBUGCTRL);
    let wdata = io.read32(FUSE_WDATA);
    report.wdata = wdata;

    if !gate_open(io.read32(FUSE_DEBUGCTRL_PLM))
        || !gate_open(io.read32(FUSE_OPT_PLM))
        || bad(ctrl)
        || (ctrl & FUSE_CTRL_STATE_MASK) != FUSE_CTRL_STATE_IDLE
        || (ctrl & FUSE_CTRL_CMD_MASK) != 0
        || poison(orig_dbg)
    {
        return Err(Error::Preflight);
    }
    if wdata != 0 {
        return Err(Error::WdataNonZero);
    }

    let cfg = io.config_read(0);
    let orig_vendor = (cfg & 0xffff) as u16;
    let orig_devid = ((cfg >> 16) & 0xffff) as u16;
    report.orig_vendor = orig_vendor;
    report.orig_devid = orig_devid;
    if cfg == u32::MAX || bad(cfg) || orig_vendor != NVIDIA_VENDOR {
        return Err(Error::Preflight);
    }
    if matches!(config, Config::Auto) && !auto_candidate(orig_devid, die_id) {
        return Err(Error::AutoUnsupported);
    }

    for (index, slot) in shadows.iter_mut().enumerate() {
        *slot = io.read32(FUSE_SHADOW_START + (index as u32) * 4);
    }
    report.pre_ovr_dis = io.read32(FUSE_OPT_DEVID_SW_OVR_DIS);
    report.pre_devid_a = io.read32(FUSE_OPT_PCIE_DEVIDA);
    report.pre_devid_b = io.read32(FUSE_OPT_PCIE_DEVIDB);
    if bad(report.pre_ovr_dis) || bad(report.pre_devid_a) || bad(report.pre_devid_b) {
        return Err(Error::Preflight);
    }

    // Row-0/1 re-sense: clears the silicon DISABLE_SW_OVERRIDE latch.
    io.write32(FUSE_DEBUGCTRL, orig_dbg | FUSE_DEBUGCTRL_SENSE_ZERO);
    let sense_result = fuse_sense_ctrl(io);
    io.write32(FUSE_DEBUGCTRL, orig_dbg);
    sense_result?;

    io.write32(FUSE_EN_SW_OVERRIDE, 1);
    report.en_sw = io.read32(FUSE_EN_SW_OVERRIDE);
    if report.en_sw != 1 {
        return Err(Error::ShadowVerify);
    }

    let mut restored = 0u32;
    let mut restore_failed = 0u32;
    for (index, &pre) in shadows.iter().enumerate() {
        let offset = FUSE_SHADOW_START + (index as u32) * 4;
        if is_devid_shadow(offset) {
            continue;
        }
        if bad(pre) {
            continue;
        }
        if io.read32(offset) != pre {
            io.write32(offset, pre);
            if io.read32(offset) == pre {
                restored += 1;
            } else {
                restore_failed += 1;
            }
        }
    }
    report.shadows_restored = restored;
    report.shadow_restore_failed = restore_failed;
    if restore_failed != 0 {
        return Err(Error::ShadowRestore);
    }

    let (active_sms, vram_mib) = if matches!(config, Config::Auto) {
        let sms = active_sms(io, die_id)?;
        let vram = usable_vram_mib(io);
        report.active_sms = sms;
        report.vram_mib = vram.unwrap_or(0);
        (sms, vram)
    } else {
        (0, None)
    };
    let target = resolve_target(config, orig_devid, die_id, active_sms, vram_mib)?;
    report.target_a = target.a;
    report.target_b = target.b;

    // Everything is validated; commit. `devid_touched` arms the wrapper's
    // fail-closed restore of the three shadows on any later error.
    report.devid_touched = true;
    io.write32(FUSE_OPT_DEVID_SW_OVR_DIS, 0);
    if io.read32(FUSE_OPT_DEVID_SW_OVR_DIS) != 0 {
        return Err(Error::DevidWrite);
    }
    io.write32(FUSE_OPT_PCIE_DEVIDA, u32::from(target.a));
    if io.read32(FUSE_OPT_PCIE_DEVIDA) != u32::from(target.a) {
        return Err(Error::DevidWrite);
    }
    io.write32(FUSE_OPT_PCIE_DEVIDB, u32::from(target.b));
    if io.read32(FUSE_OPT_PCIE_DEVIDB) != u32::from(target.b) {
        return Err(Error::DevidWrite);
    }
    io.delay_us(50);

    read_post(io, report);
    report.wdata = io.read32(FUSE_WDATA);
    if report.wdata != 0 {
        return Err(Error::WdataNonZero);
    }
    report.en_sw = io.read32(FUSE_EN_SW_OVERRIDE);
    if report.en_sw != 1 {
        return Err(Error::ShadowVerify);
    }
    let want = (u32::from(target.a) << 16) | u32::from(NVIDIA_VENDOR);
    if report.ovr_dis_after != 0
        || report.devid_a_after != u32::from(target.a)
        || report.devid_b_after != u32::from(target.b)
        || report.xve_id != want
        || report.cfg_id != want
    {
        return Err(Error::DevidVerify);
    }
    Ok(())
}

/// Run the volatile DEVID-shadow stage. Leaves `EN_SW_OVERRIDE=1` on
/// success (required for the override to remain active) and restores the
/// entry `EN_SW_OVERRIDE` value on failure after best-effort shadow rollback.
pub fn run(
    io: &mut impl Io,
    shadows: &mut [u32; FUSE_SHADOW_COUNT],
    config: Config,
) -> Report {
    let mut report = REPORT_INIT;
    let en_sw_before = io.read32(FUSE_EN_SW_OVERRIDE);
    let work = execute_body(io, shadows, config, &mut report);

    if let Err(error) = work {
        let mut final_error = error;
        if report.devid_touched {
            let ok = restore_pre(
                io,
                report.pre_ovr_dis,
                report.pre_devid_a,
                report.pre_devid_b,
            );
            report.rollback_ok = Some(ok);
            read_post(io, &mut report);
            if !ok {
                final_error = Error::RollbackFailed;
            }
        }
        // Always return EN_SW_OVERRIDE to the entry value, even when the
        // DEVID shadow rollback failed: dropping the override (when the
        // entry value was 0) is the last fail-closed lever available.
        if !bad(en_sw_before) {
            let current = io.read32(FUSE_EN_SW_OVERRIDE);
            if current != en_sw_before {
                io.write32(FUSE_EN_SW_OVERRIDE, en_sw_before);
                let after = io.read32(FUSE_EN_SW_OVERRIDE);
                report.en_sw_error_restored = Some(after == en_sw_before);
            } else {
                report.en_sw_error_restored = Some(true);
            }
        } else {
            report.en_sw_error_restored = Some(false);
        }
        report.result = Err(final_error);
        return report;
    }

    report.en_sw = io.read32(FUSE_EN_SW_OVERRIDE);
    report.result = Ok(());
    report
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PostFlrReport {
    pub result: Result<(), Error>,
    pub en_sw: u32,
    pub devid_a: u32,
    pub devid_b: u32,
    pub ovr_dis: u32,
    pub xve_id: u32,
    pub xve_rev_id: u32,
    pub cfg_id: u32,
}

const POST_FLR_INIT: PostFlrReport = PostFlrReport {
    result: Ok(()),
    en_sw: 0,
    devid_a: 0,
    devid_b: 0,
    ovr_dis: 0,
    xve_id: 0,
    xve_rev_id: 0,
    cfg_id: 0,
};

/// Read-only post-FLR verification: the volatile fuse-shadow override must
/// survive the clean FLR, the hardware ID mirror and PCI config 0x00 must
/// match the target, and `EN_SW_OVERRIDE` must still be 1.
pub fn post_flr_verify(io: &mut impl Io, expected: Pair) -> PostFlrReport {
    let mut report = POST_FLR_INIT;
    report.en_sw = io.read32(FUSE_EN_SW_OVERRIDE);
    report.devid_a = io.read32(FUSE_OPT_PCIE_DEVIDA);
    report.devid_b = io.read32(FUSE_OPT_PCIE_DEVIDB);
    report.ovr_dis = io.read32(FUSE_OPT_DEVID_SW_OVR_DIS);
    report.xve_id = io.read32(XVE_ID);
    report.xve_rev_id = io.read32(XVE_REV_ID);
    report.cfg_id = io.config_read(0);
    let want = (u32::from(expected.a) << 16) | u32::from(NVIDIA_VENDOR);
    if report.en_sw != 1
        || report.devid_a != u32::from(expected.a)
        || report.devid_b != u32::from(expected.b)
        || report.ovr_dis != 0
        || report.xve_id != want
        || report.cfg_id != want
    {
        report.result = Err(Error::PostFlrVerify);
    }
    report
}
