//! BIP3 devinit 脚本 VM：位置无关解码器 + 控制流 walk + PR #653 熔丝门校验。
//!
//! 作用域：Pascal/Maxwell VBIOS 的 BIT 'I'（devinit）脚本——宿主/PMU 重放、
//! zero-sense 开核载荷（PR #653，GP106 10de:1c02 9→10 SM）与镜像车道共用。
//!
//! 编码来源（三源交叉，逐操作码标注 provenance）：
//! - `verified`：envytools nvbios print.c/nvbios.c 双表 + GV100 经验实证
//!   （reference/cmp100-210-bootfw tools/devinit_diff.py：0x7a/0x6e 同编码）
//!   + GP104/GP106 入口 stub 算术（20 B = 6×CALL(3B)+2×DONE(1B)）；
//! - `nouveau`：执行语义按 nvkm/subdev/bios/init.c（GPL-2.0，与本仓同系；
//!   行为借鉴、独立实现）；
//! - `inferred`：0x8f/0x58/0x91 内联布局按 envytools/nouveau 转录，真机
//!   首次 decode 直方图确认前标推断。
//!
//! FUSECTRL 纪律（不可协商）：CMD_WRITE(2) 永久烧 OTP，与 SENSE_CTRL(3)
//! 只差一位。本模块允许出现在脚本里的 FUSECTRL 写值只有
//! {0x04000000, 0x04000003, 0x00000000}；FUSEADDR/FUSEWDATA/FUSETIME_* 一律
//! 拒绝。`fuse_gate()` 在 walk 报告上执行同一规则。

#![allow(dead_code)]

// ---------------------------------------------------------------------------
// 寄存器与白名单（与 tools/diag-unlock.py / tools/ssdiag 保持同步）
// ---------------------------------------------------------------------------

pub const FUSECTRL: u32 = 0x0002_1000;
pub const EN_SW_OVERRIDE: u32 = 0x0002_1040;
pub const OPT_TPC_DISABLE: u32 = 0x0002_1354;
pub const OPT_NVENC_DISABLE: u32 = 0x0002_1414;
pub const OPT_NVENC_DEFECTIVE: u32 = 0x0002_15DC;
pub const STATUS_OPT_TPC_GPC0: u32 = 0x0002_1C38;
pub const STATUS_OPT_NVENC: u32 = 0x0002_1D68;
/// GP104 whole-GPC release surface (PR #630 comment / PR #674; addresses
/// verified against docs/pascal-gp104-fuse-reference.md + evidence dump).
pub const OPT_GPC_DISABLE: u32 = 0x0002_1350;
pub const OPT_GPC_DISABLE_CP: u32 = 0x0002_122C;
pub const OPT_TPC_DISABLE_CP: u32 = 0x0002_1230;
pub const OPT_PES_DISABLE: u32 = 0x0002_1690;
pub const OPT_PES_DISABLE_CP: u32 = 0x0002_1694;
pub const OPT_GPC_DEFECTIVE: u32 = 0x0002_15C4;
pub const OPT_PES_DEFECTIVE: u32 = 0x0002_1698;
pub const STATUS_OPT_GPC: u32 = 0x0002_1C1C;
pub const STATUS_OPT_PES_GPC0: u32 = 0x0002_1DBC;
pub const GPC_BASE: u32 = 0x0050_0000; // + g*0x8000, FS_GPC at +0x2608
pub const NV_FUSE_BASE: u32 = 0x0002_1000;
pub const NV_FUSE_END: u32 = 0x0002_1F54;

/// PR #653 八只 Row 0/1 派生 OPT 影子（GP104/GP106 dev_fuse.h 同地址）。
pub const UNLOCK_SHADOWS: [u32; 8] = [
    0x0002_11F8, // OPT_JTAGKEY_ACC_DIS
    0x0002_1218, // OPT_SECURE_SEC_DEBUG_DIS
    0x0002_1324, // OPT_PRIVKEY_ACC_DIS
    0x0002_1434, // OPT_PRIV_SEC_EN
    0x0002_163C, // OPT_SECURE_SECENGINE_DEBUG_DIS
    0x0002_1640, // OPT_SECURE_PMU_DEBUG_DIS
    0x0002_1644, // OPT_SECURE_NVDEC_DEBUG_DIS
    0x0002_1648, // OPT_SECURE_AUDIO_DEBUG_DIS
];

/// FUSECTRL 唯一允许写值（PD_CTRL idle / PD_CTRL+SENSE_CTRL / 清零）。
pub const FUSECTRL_VALUES: [u32; 3] = [0x0400_0000, 0x0400_0003, 0x0000_0000];

/// Whether `addr` is an OPT/shadow fuse register the unlock payloads may
/// write (everything else inside NV_FUSE is refused unless it is a stock
/// baseline write or FUSECTRL with a whitelisted literal).
pub fn is_unlock_fuse_reg(addr: u32) -> bool {
    matches!(
        addr,
        EN_SW_OVERRIDE
            | OPT_TPC_DISABLE
            | OPT_NVENC_DISABLE
            | OPT_GPC_DISABLE
            | OPT_GPC_DISABLE_CP
            | OPT_TPC_DISABLE_CP
            | OPT_PES_DISABLE
            | OPT_PES_DISABLE_CP
    ) || UNLOCK_SHADOWS.contains(&addr)
}

/// 熔丝控制器里任何脚本都不得写的寄存器（OTP 编程路径）。
pub const FUSECTRL_FORBIDDEN: [u32; 6] = [
    0x0002_1004, // FUSEADDR
    0x0002_100C, // FUSEWDATA (write-only)
    0x0002_1010, // FUSETIME_RD1
    0x0002_1014, // FUSETIME_RD2
    0x0002_1018, // FUSETIME_PGM1
    0x0002_101C, // FUSETIME_PGM2
];

// ---------------------------------------------------------------------------
// 操作码表
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// 纯 MMIO 写
    Write,
    /// 读-改-写
    Rmw,
    /// 控制流（call/jump/done/resume/repeat/not）
    Flow,
    /// exec 位条件（门控后续写，不跳块）
    Cond,
    /// 延时
    Delay,
    /// 本类硬件上的可执行 no-op
    Noop,
    /// 仅解码：需要 BIT 侧表或硬件引擎（VGA IO/PLL/I2C/AUX/XLAT/macro），
    /// 重放一律拒绝
    Table,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prov {
    /// envytools 双表 + GV100 实证/stub 算术交叉确认
    Verified,
    /// 执行语义按 nouveau init.c
    Nouveau,
    /// 内联布局推断（真机 decode 直方图确认前）
    Inferred,
}

#[derive(Clone, Debug)]
pub struct Step {
    pub off: usize,
    pub op: u8,
    pub name: &'static str,
    pub kind: Kind,
    pub prov: Prov,
    pub size: usize,
    /// 写类目标寄存器（0x58/0x8f/0x91 为首地址）
    pub reg: Option<u32>,
    /// 多寄存器写（0xaf ZM_REG_TABLE）目标地址列表
    pub regs: Vec<u32>,
    /// ZM 直写值 / RMW data 或 add / RESET data1
    pub data: Option<u32>,
    pub mask: Option<u32>,
    /// call/jump 目标（u16 偏移）
    pub target: Option<u16>,
    /// REPEAT/COUNT 类计数；0x8f 为组数 × 每组项数已并入 size
    pub count: Option<u8>,
    /// 0x74 微秒 / 0x57 毫秒
    pub usec: Option<u16>,
    /// 0x58/0x91 内联写值
    pub values: Vec<u32>,
}

impl Step {
    /// envydis 风格渲染（bip3-dis 输出）。
    pub fn render(&self) -> String {
        let mut s = self.name.to_string();
        match self.op {
            0x7A | 0x77 => {
                s += &format!(" R[{:06x}] = {:x}", self.reg.unwrap_or(0), self.data.unwrap_or(0))
            }
            0x6E | 0x97 => {
                s += &format!(
                    " R[{:06x}] &= {:08x} |= {:08x}",
                    self.reg.unwrap_or(0),
                    self.mask.unwrap_or(0),
                    self.data.unwrap_or(0)
                )
            }
            0x47 | 0x48 => {
                s += &format!(" R[{:06x}] {} {:08x}", self.reg.unwrap_or(0),
                    if self.op == 0x47 { "&=~" } else { "|=" }, self.mask.unwrap_or(0))
            }
            0x5B | 0x5C => s += &format!(" {:04x}", self.target.unwrap_or(0)),
            0x74 => s += &format!(" {}us", self.usec.unwrap_or(0)),
            0x57 => s += &format!(" {}ms", self.usec.unwrap_or(0)),
            0x73 => s += &format!(
                " (R[101000] & {:08x}) == {:08x}",
                self.mask.unwrap_or(0),
                self.data.unwrap_or(0)
            ),
            0x75 | 0x76 => s += &format!(" {:02x}", self.count.unwrap_or(0)),
            0x56 => s += &format!(
                " {:02x} retry={}",
                self.count.unwrap_or(0),
                self.data.unwrap_or(0)
            ),
            0x33 => s += &format!(" {}", self.count.unwrap_or(0)),
            0x58 | 0x91 => {
                s += &format!(" R[{:06x}] x{}", self.reg.unwrap_or(0), self.values.len());
                for v in &self.values {
                    s += &format!("\n         {:08x}", v);
                }
            }
            0xAC => s += &format!(
                " (R[{:06x}] & {:08x}) == {:08x}",
                self.reg.unwrap_or(0),
                self.mask.unwrap_or(0),
                self.data.unwrap_or(0)
            ),
            0xAF => s += &format!(
                " {} addr(s) x{} row(s)",
                self.regs.len(),
                self.count.unwrap_or(0)
            ),
            _ => {}
        }
        s
    }
}

#[derive(Debug)]
pub struct Bip3Error(pub String);

impl std::fmt::Display for Bip3Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

fn err<T>(msg: String) -> Result<T, Bip3Error> {
    Err(Bip3Error(msg))
}

fn u16at(rom: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([rom[off], rom[off + 1]])
}

fn u32at(rom: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([rom[off], rom[off + 1], rom[off + 2], rom[off + 3]])
}

/// 单条指令解码。任何结构失败返回 Err（绝不写任何东西）。
pub fn decode_step(rom: &[u8], off: usize, ram_group_count: usize) -> Result<Step, Bip3Error> {
    if off >= rom.len() {
        return err(format!("BIP3 decode out of bounds at {off:#x}"));
    }
    let op = rom[off];
    let need = |n: usize| -> Result<(), Bip3Error> {
        if off + n > rom.len() {
            Err(Bip3Error(format!("BIP3 op {op:#04x} at {off:#x} truncated")))
        } else {
            Ok(())
        }
    };
    let mut st = Step {
        off,
        op,
        name: "",
        kind: Kind::Noop,
        prov: Prov::Verified,
        size: 1,
        reg: None,
        regs: Vec::new(),
        data: None,
        mask: None,
        target: None,
        count: None,
        usec: None,
        values: Vec::new(),
    };
    match op {
        0x7A => {
            need(9)?;
            st.name = "ZM_REG";
            st.kind = Kind::Write;
            st.size = 9;
            st.reg = Some(u32at(rom, off + 1));
            st.data = Some(u32at(rom, off + 5));
        }
        0x77 => {
            need(7)?;
            st.name = "ZM_REG16";
            st.kind = Kind::Write;
            st.size = 7;
            st.reg = Some(u32at(rom, off + 1));
            st.data = Some(u16at(rom, off + 1 + 4) as u32);
        }
        0x6E => {
            need(13)?;
            st.name = "NV_REG";
            st.kind = Kind::Rmw;
            st.size = 13;
            st.reg = Some(u32at(rom, off + 1));
            st.mask = Some(u32at(rom, off + 5));
            st.data = Some(u32at(rom, off + 9));
        }
        0x97 => {
            need(13)?;
            st.name = "ZM_MASK_ADD";
            st.kind = Kind::Rmw;
            st.prov = Prov::Nouveau;
            st.size = 13;
            st.reg = Some(u32at(rom, off + 1));
            st.mask = Some(u32at(rom, off + 5));
            st.data = Some(u32at(rom, off + 9));
        }
        0x47 | 0x48 => {
            need(9)?;
            st.name = if op == 0x47 { "ANDN_REG" } else { "OR_REG" };
            st.kind = Kind::Rmw;
            st.size = 9;
            st.reg = Some(u32at(rom, off + 1));
            st.mask = Some(u32at(rom, off + 5));
        }
        0x65 => {
            need(13)?;
            st.name = "RESET";
            st.kind = Kind::Write;
            st.prov = Prov::Nouveau;
            st.size = 13;
            st.reg = Some(u32at(rom, off + 1));
            st.data = Some(u32at(rom, off + 5));
            st.mask = Some(u32at(rom, off + 9)); // data2
        }
        0x5A => {
            need(7)?;
            st.name = "ZM_REG_INDIRECT";
            st.kind = Kind::Write;
            st.size = 7;
            st.reg = Some(u32at(rom, off + 1));
            st.data = Some(u16at(rom, off + 5) as u32); // rom 偏移
        }
        0x5F => {
            need(22)?;
            st.name = "COPY_NV_REG";
            st.kind = Kind::Rmw;
            st.size = 22;
            st.reg = Some(u32at(rom, off + 14)); // dreg
            st.mask = Some(u32at(rom, off + 18)); // dmask
        }
        0x90 => {
            need(9)?;
            st.name = "COPY_ZM_REG";
            st.kind = Kind::Rmw;
            st.size = 9;
            st.reg = Some(u32at(rom, off + 5)); // dreg
        }
        0x5B | 0x5C => {
            need(3)?;
            st.name = if op == 0x5B { "SUB_DIRECT" } else { "JUMP" };
            st.kind = Kind::Flow;
            st.size = 3;
            st.target = Some(u16at(rom, off + 1));
        }
        0x6B => {
            need(2)?;
            st.name = "SUB";
            st.kind = Kind::Flow;
            st.prov = Prov::Nouveau;
            st.size = 2;
            st.count = Some(rom[off + 1]); // script table index
        }
        0x71 | 0x72 | 0x38 | 0x36 => {
            st.name = match op {
                0x71 => "DONE",
                0x72 => "RESUME",
                0x38 => "NOT",
                _ => "END_REPEAT",
            };
            st.kind = Kind::Flow;
            st.size = 1;
            if op == 0x38 || op == 0x72 {
                st.prov = Prov::Nouveau;
            }
        }
        0x33 => {
            need(2)?;
            st.name = "REPEAT";
            st.kind = Kind::Flow;
            st.prov = Prov::Nouveau;
            st.size = 2;
            st.count = Some(rom[off + 1]);
        }
        0x74 | 0x57 => {
            need(3)?;
            st.name = if op == 0x74 { "TIME" } else { "LTIME" };
            st.kind = Kind::Delay;
            st.size = 3;
            st.usec = Some(u16at(rom, off + 1));
        }
        0x73 => {
            need(9)?;
            st.name = "STRAP_CONDITION";
            st.kind = Kind::Cond;
            st.size = 9;
            st.mask = Some(u32at(rom, off + 1));
            st.data = Some(u32at(rom, off + 5));
        }
        0x6D => {
            need(3)?;
            st.name = "RAM_CONDITION";
            st.kind = Kind::Cond;
            st.size = 3;
            st.mask = Some(rom[off + 1] as u32);
            st.data = Some(rom[off + 2] as u32);
        }
        0x75 | 0x76 => {
            need(2)?;
            st.name = if op == 0x75 { "CONDITION" } else { "IO_CONDITION" };
            st.kind = if op == 0x75 { Kind::Cond } else { Kind::Table };
            st.size = 2;
            st.count = Some(rom[off + 1]);
        }
        0x56 => {
            need(3)?;
            st.name = "CONDITION_TIME";
            st.kind = Kind::Cond;
            st.prov = Prov::Nouveau;
            st.size = 3;
            st.count = Some(rom[off + 1]);
            st.data = Some(rom[off + 2] as u32); // retry
        }
        0x58 | 0x91 => {
            need(6)?;
            st.name = if op == 0x58 { "ZM_REG_SEQUENCE" } else { "ZM_REG_GROUP" };
            st.kind = Kind::Write;
            st.prov = Prov::Inferred;
            let n = rom[off + 5] as usize;
            st.size = 6 + 4 * n;
            need(st.size)?;
            st.reg = Some(u32at(rom, off + 1));
            st.values = (0..n).map(|i| u32at(rom, off + 6 + 4 * i)).collect();
        }
        0x8F => {
            need(7)?;
            st.name = "RAM_RESTRICT_ZM_REG_GROUP";
            st.kind = Kind::Write;
            st.prov = Prov::Inferred;
            let n = rom[off + 6] as usize;
            let stride = rom[off + 5];
            st.size = 7 + 4 * n * ram_group_count.max(1);
            need(st.size)?;
            st.reg = Some(u32at(rom, off + 1));
            st.mask = Some(stride as u32);
            st.count = Some(rom[off + 6]);
            let total = n * ram_group_count.max(1);
            st.values = (0..total).map(|i| u32at(rom, off + 7 + 4 * i)).collect();
        }
        0xAC => {
            // Pascal PMU DEVINIT inline register condition (absent from the
            // host nouveau init.c interpreter): u32 reg, u32 mask, u32 value.
            need(13)?;
            st.name = "COND_NV_REG";
            st.kind = Kind::Cond;
            st.prov = Prov::Inferred;
            st.size = 13;
            st.reg = Some(u32at(rom, off + 1));
            st.mask = Some(u32at(rom, off + 5));
            st.data = Some(u32at(rom, off + 9));
        }
        0x9E => {
            // Pascal PMU DEVINIT one-byte opcode (absent from host init.c);
            // no operand, no MMIO write.
            st.name = "OP_9E";
            st.kind = Kind::Noop;
            st.prov = Prov::Inferred;
            st.size = 1;
        }
        0xAF => {
            // Pascal PMU DEVINIT table-write opcode (absent from host init.c;
            // Pascal scripts run on the PMU). Layout: u8 rows, u8 nregs,
            // nregs u32 addresses, rows * nregs u32 values (row-major).
            // GP102 86.02.39.00.01: rows=48, nregs=6, size 0x49b.
            need(3)?;
            let rows = rom[off + 1] as usize;
            let nregs = rom[off + 2] as usize;
            let hdr = 3 + 4 * nregs;
            let nvals = rows * nregs;
            st.name = "ZM_REG_TABLE";
            st.kind = Kind::Write;
            st.prov = Prov::Inferred;
            st.size = hdr + 4 * nvals;
            need(st.size)?;
            st.count = Some(rows as u8);
            st.regs = (0..nregs).map(|i| u32at(rom, off + 3 + 4 * i)).collect();
            st.values = (0..nvals).map(|i| u32at(rom, off + hdr + 4 * i)).collect();
        }
        0x63 | 0x8C | 0x8D | 0x8E | 0x92 => {
            st.name = match op {
                0x63 => "COMPUTE_MEM",
                0x8C => "RESET_BEGUN",
                0x8D => "RESET_END",
                0x8E => "GPIO",
                _ => "RESERVED92",
            };
            st.size = 1;
        }
        0xAA => {
            // nouveau init_reserved: 4-byte reserved (Volta VDT legacy shape)
            need(4)?;
            st.name = "RESERVED_AA";
            st.kind = Kind::Noop;
            st.prov = Prov::Nouveau;
            st.size = 4;
        }
        // --- decode-only（table 类）---
        0x32 => {
            need(7)?;
            let n = rom[off + 6] as usize;
            st.name = "IO_RESTRICT_PROG";
            st.kind = Kind::Table;
            st.size = 11 + 4 * n;
            need(st.size)?;
            st.count = Some(n as u8);
        }
        0x34 => {
            need(8)?;
            let n = rom[off + 7] as usize;
            st.name = "IO_RESTRICT_PLL";
            st.kind = Kind::Table;
            st.size = 12 + 2 * n;
            need(st.size)?;
            st.count = Some(n as u8);
        }
        0x3A => {
            need(3)?;
            let extra = rom[off + 2] as usize;
            let cond = rom[off + 1];
            st.name = "GENERIC_CONDITION";
            st.kind = Kind::Table;
            // known conditions consume only the 3-byte header; unknown add `size`
            st.size = if matches!(cond, 0 | 1 | 2 | 5 | 7) { 3 } else { 3 + extra };
            need(st.size)?;
            st.count = Some(cond);
        }
        0x37 | 0x39 | 0x3B | 0x3C | 0x4B | 0x4F | 0x52 | 0x53 | 0x59 | 0x5E
        | 0x62 | 0x66 | 0x67 | 0x68 | 0x69 | 0x6F | 0x78 | 0x79 | 0x96 | 0x9A => {
            let (name, size): (&'static str, usize) = match op {
                0x37 => ("COPY", 11),
                0x39 => ("IO_FLAG_CONDITION", 2),
                0x3B => ("IO_MASK_OR", 2),
                0x3C => ("IO_OR", 2),
                0x4B => ("PLL2", 9),
                0x4F => ("TMDS", 5),
                0x52 => ("CR", 4),
                0x53 => ("ZM_CR", 3),
                0x59 => ("PLL_INDIRECT", 7),
                0x5E => ("I2C_IF", 6),
                0x62 => ("ZM_INDEX_IO", 5),
                0x66 => ("CONFIGURE_MEM", 1),
                0x67 => ("CONFIGURE_CLK", 1),
                0x68 => ("CONFIGURE_PREINIT", 1),
                0x69 => ("IO", 5),
                0x6F => ("MACRO", 2),
                0x78 => ("INDEX_IO", 6),
                0x79 => ("PLL", 7),
                0x96 => ("XLAT", 17),
                _ => ("I2C_LONG_IF", 7),
            };
            need(size)?;
            st.name = name;
            st.kind = Kind::Table;
            st.size = size;
        }
        0x49 => {
            need(18)?;
            let n = rom[off + 17] as usize;
            st.name = "INDEX_ADDRESS_LATCHED";
            st.kind = Kind::Table;
            st.size = 18 + 2 * n;
            need(st.size)?;
            st.count = Some(n as u8);
        }
        0x4A => {
            need(7)?;
            let n = rom[off + 6] as usize;
            st.name = "IO_RESTRICT_PLL2";
            st.kind = Kind::Table;
            st.size = 11 + 4 * n;
            need(st.size)?;
            st.count = Some(n as u8);
        }
        0x4C => {
            need(4)?;
            let n = rom[off + 3] as usize;
            st.name = "I2C_BYTE";
            st.kind = Kind::Table;
            st.size = 4 + 3 * n;
            need(st.size)?;
            st.count = Some(n as u8);
        }
        0x4D => {
            need(4)?;
            let n = rom[off + 3] as usize;
            st.name = "ZM_I2C_BYTE";
            st.kind = Kind::Table;
            st.size = 4 + 2 * n;
            need(st.size)?;
            st.count = Some(n as u8);
        }
        0x4E => {
            need(4)?;
            let n = rom[off + 3] as usize;
            st.name = "ZM_I2C";
            st.kind = Kind::Table;
            st.size = 4 + n;
            need(st.size)?;
            st.count = Some(n as u8);
        }
        0x50 => {
            need(3)?;
            let n = rom[off + 2] as usize;
            st.name = "ZM_TMDS_GROUP";
            st.kind = Kind::Table;
            st.size = 3 + 2 * n;
            need(st.size)?;
            st.count = Some(n as u8);
        }
        0x51 => {
            need(5)?;
            let n = rom[off + 4] as usize;
            st.name = "CR_INDEX_ADDR_LATCH";
            st.kind = Kind::Table;
            st.size = 5 + n;
            need(st.size)?;
            st.count = Some(n as u8);
        }
        0x54 => {
            need(2)?;
            let n = rom[off + 1] as usize;
            st.name = "ZM_CR_GROUP";
            st.kind = Kind::Table;
            st.size = 2 + 2 * n;
            need(st.size)?;
            st.count = Some(n as u8);
        }
        0x87 => {
            need(2)?;
            st.name = "RAM_RESTRICT_PLL";
            st.kind = Kind::Table;
            st.size = 2 + 4 * ram_group_count.max(1);
            need(st.size)?;
        }
        0x98 => {
            need(6)?;
            let n = rom[off + 5] as usize;
            st.name = "AUXCH";
            st.kind = Kind::Table;
            st.size = 6 + 2 * n;
            need(st.size)?;
            st.count = Some(n as u8);
        }
        0x99 => {
            need(6)?;
            let n = rom[off + 5] as usize;
            st.name = "ZM_AUXCH";
            st.kind = Kind::Table;
            st.size = 6 + n;
            need(st.size)?;
            st.count = Some(n as u8);
        }
        0xA9 => {
            need(2)?;
            let n = rom[off + 1] as usize;
            st.name = "GPIO_NE";
            st.kind = Kind::Table;
            st.size = 2 + n;
            need(st.size)?;
            st.count = Some(n as u8);
        }
        _ => {
            return err(format!(
                "BIP3 unknown opcode {op:#04x} at {off:#x} (bytes {})",
                rom[off..(off + 8).min(rom.len())]
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            ))
        }
    }
    Ok(st)
}

// ---------------------------------------------------------------------------
// 控制流 walk
// ---------------------------------------------------------------------------

#[derive(Default, Debug)]
pub struct WalkReport {
    /// offset -> step（全部可达指令）
    pub steps: std::collections::BTreeMap<usize, Step>,
    /// call/jump 目标集合（不得被补丁覆盖）
    pub targets: std::collections::BTreeSet<usize>,
    /// 全部 MMIO 写/RMW：(name, addr, value_or_none, is_rmw)
    pub writes: Vec<(&'static str, u32, Option<u32>, bool)>,
    /// 操作码直方图（名字 -> 计数）
    pub histogram: std::collections::BTreeMap<&'static str, usize>,
    /// 未知/失败（空 = 干净）
    pub errors: Vec<String>,
}

impl WalkReport {
    /// 指令字节跨度集合（用于空闲 0x71 区判定的覆盖查询）。
    pub fn covered(&self, off: usize) -> bool {
        // BTreeMap range 查询：找 <= off 的最近指令，看 span 是否覆盖
        use std::ops::Bound;
        self.steps
            .range((Bound::Unbounded, Bound::Included(off)))
            .next_back()
            .is_some_and(|(_, s)| off < s.off + s.size)
    }
}

/// BIT 'I' token data offset + token length (needed for side tables).
fn bit_i_data(rom: &[u8]) -> Option<(usize, u16)> {
    bit_tokens(rom)
        .into_iter()
        .find(|(id, ..)| *id == b'I')
        .map(|(_, _, len, off)| (off as usize, len))
}

/// nouveau init_macro_table: BIT 'I' data + 0x04 (u16, 0 = absent).
fn macro_table_ptr(rom: &[u8]) -> Option<usize> {
    let (data, len) = bit_i_data(rom)?;
    if len < 6 || data + 6 > rom.len() {
        return None;
    }
    let p = u16at(rom, data + 4) as usize;
    if p == 0 { None } else { Some(p) }
}

/// 从 entry 做控制流解码（只读）。跟随 SUB_DIRECT/JUMP；本 VM 的条件
/// 门控写而不跳块，条件代码即线性流。REPEAT 体按线性流解码。
/// 指令跨度不得重叠（目标指向指令中间 → 拒绝）；0x6b 间接 SUB 需要脚本
/// 表解析，本 walk 拒绝（fail-closed）。
pub fn walk(rom: &[u8], entry: usize, ram_group_count: usize) -> Result<WalkReport, Bip3Error> {
    let mut rep = WalkReport::default();
    let mut pending = vec![entry];
    let mut seen_frames = std::collections::BTreeSet::new();
    let mut occupied = vec![false; rom.len()];
    while let Some(frame) = pending.pop() {
        if !seen_frames.insert(frame) {
            continue;
        }
        let mut off = frame;
        for _ in 0..2_000_000 {
            if off >= rom.len() {
                return Err(Bip3Error(format!("walk left the rom at {off:#x}")));
            }
            if rep.steps.contains_key(&off) {
                break; // 汇入已解码流
            }
            if occupied[off] {
                return Err(Bip3Error(format!(
                    "walk target {off:#x} lands inside an already-decoded instruction"
                )));
            }
            let st = match decode_step(rom, off, ram_group_count) {
                Ok(s) => s,
                Err(e) => return Err(e),
            };
            let end = off + st.size;
            if end > rom.len() {
                return Err(Bip3Error(format!(
                    "walk instruction at {off:#x} ({} B) runs past the rom",
                    st.size
                )));
            }
            if occupied[off..end].iter().any(|&b| b) {
                return Err(Bip3Error(format!(
                    "walk decoded an instruction at {off:#x} overlapping an earlier span"
                )));
            }
            for b in &mut occupied[off..end] {
                *b = true;
            }
            let (name, kind) = (st.name, st.kind);
            let (w_reg, w_data) = (st.reg, st.data);
            let (is_write, is_rmw) = (matches!(kind, Kind::Write), matches!(kind, Kind::Rmw));
            let (target, op) = (st.target, st.op);
            let values = st.values.clone();
            let regs = st.regs.clone();
            let stride = st.mask.unwrap_or(0);
            let count = st.count.unwrap_or(0) as usize;
            rep.histogram.entry(name).and_modify(|c| *c += 1).or_insert(1);
            match op {
                0x58 => {
                    let base = w_reg.unwrap_or(0);
                    for (i, v) in values.iter().enumerate() {
                        rep.writes.push((name, base.wrapping_add(4 * i as u32), Some(*v), false));
                    }
                }
                0x91 => {
                    // nouveau init_zm_reg_group: every value writes the same addr
                    let base = w_reg.unwrap_or(0);
                    for v in &values {
                        rep.writes.push((name, base, Some(*v), false));
                    }
                }
                0x8F => {
                    let base = w_reg.unwrap_or(0);
                    let groups = ram_group_count.max(1);
                    for i in 0..count {
                        let addr = base.wrapping_add(stride.wrapping_mul(i as u32));
                        for j in 0..groups {
                            if let Some(v) = values.get(i * groups + j) {
                                rep.writes.push((name, addr, Some(*v), false));
                            }
                        }
                    }
                }
                0xAF => {
                    let nregs = regs.len();
                    for i in 0..count {
                        for j in 0..nregs {
                            if let Some(v) = values.get(i * nregs + j) {
                                rep.writes.push((name, regs[j], Some(*v), false));
                            }
                        }
                    }
                }
                0x65 => {
                    let reg = w_reg.unwrap_or(0);
                    rep.writes.push((name, reg, w_data, false));
                    rep.writes.push((name, reg, st.mask, false));
                    rep.writes.push((name, 0x0018_4C, None, true));
                    rep.writes.push((name, 0x0018_50, None, true));
                }
                0x5A => {
                    let ro = w_data.unwrap_or(0) as usize;
                    if ro + 4 > rom.len() {
                        return Err(Bip3Error(format!(
                            "ZM_REG_INDIRECT at {off:#x} points outside the rom ({ro:#x})"
                        )));
                    }
                    let v = u32at(rom, ro);
                    rep.writes.push((name, w_reg.unwrap_or(0), Some(v), false));
                }
                0x32 => {
                    // IO_RESTRICT_PROG: init_wr32(reg, data[i == conf]) - every
                    // table value can be written to the same register.
                    let reg = u32at(rom, off + 7);
                    for i in 0..count {
                        let e = off + 11 + i * 4;
                        if e + 4 > rom.len() {
                            return Err(Bip3Error(format!(
                                "IO_RESTRICT_PROG at {off:#x} table runs past rom"
                            )));
                        }
                        rep.writes.push((name, reg, Some(u32at(rom, e)), false));
                    }
                }
                0x6F => {
                    // MACRO: table + macro*8 -> (addr, data), arbitrary MMIO write.
                    if let Some(table) = macro_table_ptr(rom) {
                        let idx = rom.get(off + 1).copied().unwrap_or(0) as usize;
                        let e = table.checked_add(idx * 8).ok_or_else(|| {
                            Bip3Error(format!("MACRO at {off:#x} table offset overflow"))
                        })?;
                        if e + 8 > rom.len() {
                            return Err(Bip3Error(format!(
                                "MACRO at {off:#x} (idx {idx:#x}) table {table:#x} entry outside rom"
                            )));
                        }
                        rep.writes.push((name, u32at(rom, e), Some(u32at(rom, e + 4)), false));
                    }
                }
                0x96 => {
                    // XLAT: init_mask(daddr, ~dmask, data) - arbitrary RMW target.
                    rep.writes.push((name, u32at(rom, off + 8), None, true));
                }
                _ if is_write || is_rmw => {
                    rep.writes.push((name, w_reg.unwrap_or(0), w_data, is_rmw));
                }
                _ => {}
            }
            let size = st.size;
            rep.steps.insert(off, st);
            match op {
                0x5B => {
                    let t = target.unwrap_or(0) as usize;
                    rep.targets.insert(t);
                    pending.push(t);
                }
                0x5C => {
                    let t = target.unwrap_or(0) as usize;
                    rep.targets.insert(t);
                    pending.push(t);
                    pending.push(off + size); // condition-disabled fallthrough
                    break;
                }
                0x6B => {
                    return Err(Bip3Error(format!(
                        "indirect SUB (0x6b) at {off:#x} needs the script table - refusing to walk"
                    )));
                }
                0x71 => break, // DONE 结束本帧
                _ => {}
            }
            off += size;
        }
    }
    Ok(rep)
}

// ---------------------------------------------------------------------------
// PR #653 熔丝门
// ---------------------------------------------------------------------------

/// Normalize the stock script's NV_FUSE writes into the baseline a patched
/// image may keep unchanged. Stock Pascal devinit legitimately programs many
/// OPT shadow registers (GP102 writes 0x21800..0x21a3c, etc.), so the strict
/// unlock allowlist applies only to writes the patch adds.
pub fn fuse_baseline(
    writes: &[(&'static str, u32, Option<u32>, bool)],
) -> std::collections::BTreeSet<(u32, Option<u32>, bool)> {
    let mut out = std::collections::BTreeSet::new();
    for (_name, raw_addr, val, rmw) in writes {
        let base = raw_addr & !0x0000_0003;
        let core = base & 0x1FFF_FFFF;
        if base & 0xE000_0000 != 0 {
            continue;
        }
        if (NV_FUSE_BASE..=NV_FUSE_END).contains(&core) {
            out.insert((core, *val, *rmw));
        }
    }
    out
}

/// 校验解码写集：NV_FUSE 块内只允许 FUSECTRL 白名单三值 + 解锁 allowlist
/// （EN_SW_OVERRIDE/OPT_TPC/OPT_NVENC/GP104 GPC+TPC+PES 及 `_CP` 镜像/
/// 八影子）+ baseline 中 stock 脚本原有的不变写；
/// FUSEADDR/FUSEWDATA/FUSETIME_* 一律违规。返回违规描述（空 = 干净）。
pub fn fuse_gate_with_baseline(
    writes: &[(&'static str, u32, Option<u32>, bool)],
    baseline: &std::collections::BTreeSet<(u32, Option<u32>, bool)>,
) -> Vec<String> {
    let mut v = Vec::new();
    for (name, raw_addr, val, rmw) in writes {
        // nouveau init_nvreg: clear low 2 bits; bits 31/30/29 are display
        // head/OR/link selectors that add small runtime offsets. Normalize low
        // bits for every write and refuse flag-mangled addresses that could
        // resolve into the NV_FUSE block, so 0x80021000-style encodings cannot
        // bypass the allowlist.
        let base = raw_addr & !0x0000_0003;
        let core = base & 0x1FFF_FFFF;
        let flagged = base & 0xE000_0000 != 0;
        if flagged {
            if core <= NV_FUSE_END && core.saturating_add(0x8000) > NV_FUSE_BASE {
                v.push(format!(
                    "{name} writes flag-mangled address {raw_addr:#010x} (core {core:#010x}) that can resolve into the NV_FUSE block - refusing"
                ));
            }
            continue;
        }
        let addr = &core;
        if FUSECTRL_FORBIDDEN.contains(addr) {
            v.push(format!("{name} writes forbidden {addr:#010x} (OTP programming path)"));
        } else if *addr == FUSECTRL {
            // FUSECTRL must be a plain literal ZM_REG write with a whitelisted
            // value. RMW/indirect writes (0x6e/0x47/0x48/0x97/0x5f/0x90/0x5a)
            // could compute CMD_WRITE=2 at runtime in the firmware-only image
            // lane, so they are refused regardless of their static operands.
            match val {
                Some(v) if !*rmw && FUSECTRL_VALUES.contains(v) => {}
                _ => v.push(format!(
                    "{name} writes FUSECTRL={} (rmw={rmw}); only a plain ZM_REG literal in \
                     0x04000000/0x04000003/0x00000000 is allowed (CMD_WRITE=2 burns OTP)",
                    val.map(|x| format!("{x:#010x}")).unwrap_or_else(|| "unknown".into())
                )),
            }
        } else if (NV_FUSE_BASE..=NV_FUSE_END).contains(addr)
            && *addr != FUSECTRL
            && !is_unlock_fuse_reg(*addr)
            && !baseline.contains(&(*addr, *val, *rmw))
        {
            v.push(format!(
                "{name} writes NV_FUSE-block {addr:#010x} outside the unlock allowlist"
            ));
        }
    }
    v
}

pub fn fuse_gate(writes: &[(&'static str, u32, Option<u32>, bool)]) -> Vec<String> {
    fuse_gate_with_baseline(writes, &std::collections::BTreeSet::new())
}

// ---------------------------------------------------------------------------
// BIT 'I'（devinit）结构定位
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub struct DevinitStructs {
    pub data: usize,
    pub script_table: Option<usize>,
    pub condition_table: Option<usize>,
    pub scripts: Vec<usize>,
}

/// 枚举 BIT token (id, rev, len, offset)。
pub fn bit_tokens(rom: &[u8]) -> Vec<(u8, u8, u16, u16)> {
    let mut bit_off = None;
    let scan_end = rom.len().min(0x2000);
    let mut a = 0;
    while a + 6 <= scan_end {
        if u16at(rom, a) == 0xB8FF && &rom[a + 2..a + 6] == b"BIT\x00" {
            if a + 9 > rom.len() {
                break;
            }
            let hs = rom[a + 8] as usize;
            if hs >= 12 && a + hs <= rom.len()
                && rom[a..a + hs].iter().fold(0u8, |x, &b| x.wrapping_add(b)) == 0
            {
                bit_off = Some(a);
                break;
            }
        }
        a += 2;
    }
    let Some(bit_off) = bit_off else { return Vec::new() };
    if bit_off + 11 > rom.len() {
        return Vec::new();
    }
    let hdr = rom[bit_off + 8] as usize;
    let stride = rom[bit_off + 9] as usize;
    let count = rom[bit_off + 10] as usize;
    if !(6..=8).contains(&stride) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for i in 0..count {
        let e = bit_off + hdr + i * stride;
        if e + 6 > rom.len() {
            break;
        }
        out.push((rom[e], rom[e + 1], u16at(rom, e + 2), u16at(rom, e + 4)));
    }
    out
}

/// 定位 BIT 'I'：script_table@I+0、condition@I+6（nouveau init_table 布局）。
/// 返回 None 当无 'I' token 或 script table 为空。
pub fn devinit_structs(rom: &[u8]) -> Option<DevinitStructs> {
    for (tid, _rev, len, off) in bit_tokens(rom) {
        if tid == b'I' {
            let data = off as usize;
            if data + 8 > rom.len() {
                return None;
            }
            let st = u16at(rom, data) as usize;
            let cond = u16at(rom, data + 6) as usize;
            let mut scripts = Vec::new();
            if st != 0 {
                for i in 0..64 {
                    let e = st + 2 * i;
                    if e + 2 > rom.len() {
                        break;
                    }
                    let v = u16at(rom, e) as usize;
                    if v == 0 {
                        break;
                    }
                    scripts.push(v);
                }
            }
            // nouveau nvbios_post also runs init_unknown_script: BIT 'I'
            // data + 0x0e (u16) when the token length is >= 16.
            if len >= 16 && data + 16 <= rom.len() {
                let unk = u16at(rom, data + 14) as usize;
                if unk != 0 && !scripts.contains(&unk) {
                    scripts.push(unk);
                }
            }
            if scripts.is_empty() {
                return None;
            }
            return Some(DevinitStructs {
                data,
                script_table: (st != 0).then_some(st),
                condition_table: (cond != 0).then_some(cond),
                scripts,
            });
        }
    }
    None
}

// ---------------------------------------------------------------------------
// zero-sense 载荷字节（PR #653 run 2 序列）
// ---------------------------------------------------------------------------

/// 组装 zero-sense 前导载荷原始字节：FUSECTRL PD_CTRL idle → +SENSE_CTRL →
/// 5 ms → 清零 → 5 ms → EN_SW_OVERRIDE=1 → OPT_TPC_DISABLE=0 → 八影子恢复
/// stock 值。`shadows` 为八只影子的 stock 读回值（按 UNLOCK_SHADOWS 序）。
pub fn unlock_payload_bytes(shadows: &[u32; 8]) -> Vec<u8> {
    unlock_payload_bytes_with_opt(shadows, 0)
}

/// Same payload with an explicit `OPT_TPC_DISABLE` write value. Full unlock
/// writes 0; partial diagnostic runs keep un-released TPCs disabled.
pub fn unlock_payload_bytes_with_opt(shadows: &[u32; 8], opt_tpc_disable: u32) -> Vec<u8> {
    unlock_payload_bytes_full(shadows, opt_tpc_disable, None)
}

/// Full zero-sense payload with optional `OPT_NVENC_DISABLE` release (PR
/// #674: stock 0x2 -> 0x0 unlocks NVENC1). When the NVENC write is present
/// the four consecutive Row 0/1 shadows at 0x2163c..0x21648 are restored
/// with one 0x58 ZM_REG_SEQUENCE (22 B instead of 36 B), keeping the payload
/// at 118 B so it still fits the two GP104/GP102 0x71 padding slots
/// (100 B + 31 B, 8 B of CALL/DONE seams -> 123 B usable).
pub fn unlock_payload_bytes_full(
    shadows: &[u32; 8],
    opt_tpc_disable: u32,
    opt_nvenc_disable: Option<u32>,
) -> Vec<u8> {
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
    zm(FUSECTRL, 0x0400_0000, &mut out);
    zm(FUSECTRL, 0x0400_0003, &mut out);
    sleep(5000, &mut out);
    zm(FUSECTRL, 0x0000_0000, &mut out);
    sleep(5000, &mut out);
    zm(EN_SW_OVERRIDE, 1, &mut out);
    zm(OPT_TPC_DISABLE, opt_tpc_disable, &mut out);
    if let Some(v) = opt_nvenc_disable {
        zm(OPT_NVENC_DISABLE, v, &mut out);
        for (i, a) in UNLOCK_SHADOWS[..4].iter().enumerate() {
            zm(*a, shadows[i], &mut out);
        }
        // 0x58 ZM_REG_SEQUENCE: base reg, count, then count u32 values.
        out.push(0x58);
        out.extend_from_slice(&UNLOCK_SHADOWS[4].to_le_bytes());
        out.push(4);
        for v in &shadows[4..] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    } else {
        for (i, a) in UNLOCK_SHADOWS.iter().enumerate() {
            zm(*a, shadows[i], &mut out);
        }
    }
    out
}

/// Register values written by a GP104 whole-GPC release payload.
/// Adjacent register pairs are emitted with 0x58 ZM_REG_SEQUENCE (14 B per
/// pair instead of 18 B) and the last four shadows are one 0x58 sequence,
/// keeping the payload at 142 B (151 B with NVENC) instead of 186+ B.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpcReleaseValues {
    pub opt_gpc_disable: u32,
    pub opt_tpc_disable: u32,
    pub opt_gpc_disable_cp: u32,
    pub opt_tpc_disable_cp: u32,
    pub opt_pes_disable: u32,
    pub opt_pes_disable_cp: u32,
    pub opt_nvenc_disable: Option<u32>,
}

/// Full GP104/GP100 GPC/TPC/PES surface payload (PR #630 / #674): zero-sense
/// FUSECTRL sequence, EN_SW_OVERRIDE=1, the six GPC/TPC/PES disable shadows
/// and their `_CP` mirrors as three contiguous `0x58` pairs, optional
/// NVENC write, and the stock Row 0/1 shadows (last four compacted).
///
/// `skip_jtagkey_shadow` is the GP100 policy: OPT_JTAGKEY_ACC_DIS (0x211f8)
/// is R--4R read-only (no shadow write), so its ZM write is omitted. The
/// payload is then 9 B shorter: 133 B without NVENC / 142 B with (GP104:
/// 142 B / 151 B). The GP100 payload is also used for TPC-only releases
/// (GPU0 evidence: GPC_DISABLE=0, PES=0x2 preserved, TPC + CP mirror cleared).
pub fn unlock_payload_bytes_gpc_release_with_shadow_policy(
    shadows: &[u32; 8],
    w: &GpcReleaseValues,
    skip_jtagkey_shadow: bool,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(160);
    let zm = |reg: u32, val: u32, out: &mut Vec<u8>| {
        out.push(0x7A);
        out.extend_from_slice(&reg.to_le_bytes());
        out.extend_from_slice(&val.to_le_bytes());
    };
    let sleep = |us: u16, out: &mut Vec<u8>| {
        out.push(0x74);
        out.extend_from_slice(&us.to_le_bytes());
    };
    let seq = |base: u32, values: &[u32], out: &mut Vec<u8>| {
        out.push(0x58);
        out.extend_from_slice(&base.to_le_bytes());
        out.push(values.len() as u8);
        for v in values {
            out.extend_from_slice(&v.to_le_bytes());
        }
    };
    zm(FUSECTRL, 0x0400_0000, &mut out);
    zm(FUSECTRL, 0x0400_0003, &mut out);
    sleep(5000, &mut out);
    zm(FUSECTRL, 0x0000_0000, &mut out);
    sleep(5000, &mut out);
    zm(EN_SW_OVERRIDE, 1, &mut out);
    // Contiguous pairs: 0x21350/0x21354, 0x2122c/0x21230, 0x21690/0x21694.
    seq(OPT_GPC_DISABLE, &[w.opt_gpc_disable, w.opt_tpc_disable], &mut out);
    seq(OPT_GPC_DISABLE_CP, &[w.opt_gpc_disable_cp, w.opt_tpc_disable_cp], &mut out);
    seq(OPT_PES_DISABLE, &[w.opt_pes_disable, w.opt_pes_disable_cp], &mut out);
    if let Some(v) = w.opt_nvenc_disable {
        zm(OPT_NVENC_DISABLE, v, &mut out);
    }
    let (first, first_values) = if skip_jtagkey_shadow {
        (&UNLOCK_SHADOWS[1..4], &shadows[1..4])
    } else {
        (&UNLOCK_SHADOWS[..4], &shadows[..4])
    };
    for (a, v) in first.iter().zip(first_values.iter()) {
        zm(*a, *v, &mut out);
    }
    seq(UNLOCK_SHADOWS[4], &shadows[4..], &mut out);
    out
}

/// GP104 default wrapper (all eight shadows written).
pub fn unlock_payload_bytes_gpc_release(
    shadows: &[u32; 8],
    w: &GpcReleaseValues,
) -> Vec<u8> {
    unlock_payload_bytes_gpc_release_with_shadow_policy(shadows, w, false)
}

/// PR #674 two-pass XVE SW_RESET — pass 1 payload: Row 0/1 zero-sense,
/// `EN_SW_OVERRIDE=1`, the NVENC release value, and the stock Row 0/1
/// shadow restore. No GPC/TPC/PES writes (pass 2 applies those after the
/// preserving SW_RESET); `OPT_TPC_DISABLE` stays at stock until pass 2.
/// Compact shadows keep this at 109 B on GP104/P4000 (100 B on GP100 with
/// the read-only 0x211f8 shadow omitted), fitting the 100+31 B padding
/// budget (123 B after CALL/DONE seams).
pub fn unlock_payload_bytes_two_pass_stage1(
    shadows: &[u32; 8],
    opt_nvenc_disable: u32,
    skip_jtagkey_shadow: bool,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(112);
    let zm = |reg: u32, val: u32, out: &mut Vec<u8>| {
        out.push(0x7A);
        out.extend_from_slice(&reg.to_le_bytes());
        out.extend_from_slice(&val.to_le_bytes());
    };
    let sleep = |us: u16, out: &mut Vec<u8>| {
        out.push(0x74);
        out.extend_from_slice(&us.to_le_bytes());
    };
    zm(FUSECTRL, 0x0400_0000, &mut out);
    zm(FUSECTRL, 0x0400_0003, &mut out);
    sleep(5000, &mut out);
    zm(FUSECTRL, 0x0000_0000, &mut out);
    sleep(5000, &mut out);
    zm(EN_SW_OVERRIDE, 1, &mut out);
    zm(OPT_NVENC_DISABLE, opt_nvenc_disable, &mut out);
    let (first, first_values) = if skip_jtagkey_shadow {
        (&UNLOCK_SHADOWS[1..4], &shadows[1..4])
    } else {
        (&UNLOCK_SHADOWS[..4], &shadows[..4])
    };
    for (a, v) in first.iter().zip(first_values.iter()) {
        zm(*a, *v, &mut out);
    }
    out.push(0x58);
    out.extend_from_slice(&UNLOCK_SHADOWS[4].to_le_bytes());
    out.push(4);
    for v in &shadows[4..] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// PR #674 two-pass XVE SW_RESET — pass 2 payload (NO zero-sense): pass 1
/// already cleared the Row 0/1 gate and restored the shadows; SW_RESET
/// preserves `EN_SW_OVERRIDE`, the target OPT values and all eight shadows.
/// This payload only writes `EN_SW_OVERRIDE=1` plus the final
/// GPC/TPC/PES/CP/NVENC values (three 0x58 pairs for surfaces, or a plain
/// `OPT_TPC_DISABLE` write on GP102/GP106), at most 60 B.
pub fn unlock_payload_bytes_two_pass_stage2(
    opt_tpc_disable: u32,
    gpc_release: Option<&GpcReleaseValues>,
    opt_nvenc_disable: Option<u32>,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(64);
    let zm = |reg: u32, val: u32, out: &mut Vec<u8>| {
        out.push(0x7A);
        out.extend_from_slice(&reg.to_le_bytes());
        out.extend_from_slice(&val.to_le_bytes());
    };
    let seq = |base: u32, values: &[u32], out: &mut Vec<u8>| {
        out.push(0x58);
        out.extend_from_slice(&base.to_le_bytes());
        out.push(values.len() as u8);
        for v in values {
            out.extend_from_slice(&v.to_le_bytes());
        }
    };
    zm(EN_SW_OVERRIDE, 1, &mut out);
    if let Some(w) = gpc_release {
        // Contiguous pairs: 0x21350/0x21354, 0x2122c/0x21230, 0x21690/0x21694.
        seq(OPT_GPC_DISABLE, &[w.opt_gpc_disable, opt_tpc_disable], &mut out);
        seq(OPT_GPC_DISABLE_CP, &[w.opt_gpc_disable_cp, w.opt_tpc_disable_cp], &mut out);
        seq(OPT_PES_DISABLE, &[w.opt_pes_disable, w.opt_pes_disable_cp], &mut out);
        if let Some(v) = opt_nvenc_disable.or(w.opt_nvenc_disable) {
            zm(OPT_NVENC_DISABLE, v, &mut out);
        }
    } else {
        zm(OPT_TPC_DISABLE, opt_tpc_disable, &mut out);
        if let Some(v) = opt_nvenc_disable {
            zm(OPT_NVENC_DISABLE, v, &mut out);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Generic BIP3 payload builder (falcgen bip3-gen)
// ---------------------------------------------------------------------------

/// A generic Pascal/Maxwell BIP3 DEVINIT payload request. The payload is a
/// concatenation of BIP3 register-write instructions:
///
/// 1. optional Row 0/1 zero-sense preamble (3x FUSECTRL + two 5 ms waits),
/// 2. optional `EN_SW_OVERRIDE=1`,
/// 3. arbitrary `(register_offset, value)` writes in caller order,
/// 4. optional stock restore of the eight Row 0/1 shadows (skipping caller
///    listed addresses such as GP100's read-only `0x211f8`).
///
/// Consecutive ascending addresses are compacted into one `0x58` sequence
/// when `compact` is true (same semantics, fewer bytes); pass `compact=false`
/// for one `0x7A ZM_REG` per write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bip3PayloadSpec {
    pub zero_sense: bool,
    pub en_sw: bool,
    pub writes: Vec<(u32, u32)>,
    pub shadows: Option<[u32; 8]>,
    pub skip_shadow_addrs: Vec<u32>,
    pub compact: bool,
    /// Maximum values per `0x58` sequence (2..=255, default 255). Lower this
    /// when a ROM's free `0x71` runs are too small for one long sequence
    /// instruction (a sequence cannot cross a CALL/DONE seam).
    pub max_seq_values: u8,
}

impl Default for Bip3PayloadSpec {
    fn default() -> Self {
        Self {
            zero_sense: false,
            en_sw: false,
            writes: Vec::new(),
            shadows: None,
            skip_shadow_addrs: Vec::new(),
            compact: true,
            max_seq_values: 255,
        }
    }
}

/// Hard safety gates shared by every generated BIP3 write:
/// - FUSECTRL accepts only the three whitelisted literals (CMD_WRITE=2 burns
///   OTP and is refused);
/// - FUSEADDR/FUSEWDATA/FUSETIME_* are never emitted;
/// - flag-mangled high address bits that can resolve into the NV_FUSE block
///   are refused (mirrors the walker's fuse_gate normalization).
///
/// Other register offsets are allowed verbatim: `bip3-gen` is a research
/// payload generator, so arbitrary offsets can be expressed. NV_FUSE offsets
/// outside the known unlock allowlist are allowed here but reported by the
/// CLI as research-only (the ssdiag/diag-unlock replay gate remains strict).
fn validate_payload_write(addr: u32, val: u32) -> Result<(), Bip3Error> {
    let base = addr & !0x0000_0003;
    let core = base & 0x1FFF_FFFF;
    let flagged = base & 0xE000_0000 != 0;
    if flagged {
        if core <= NV_FUSE_END && core.saturating_add(0x8000) > NV_FUSE_BASE {
            return Err(Bip3Error(format!(
                "write {addr:#010x} (core {core:#010x}) is flag-mangled and can resolve into \
                 the NV_FUSE block - refusing"
            )));
        }
        return Ok(());
    }
    if core == FUSECTRL {
        if !FUSECTRL_VALUES.contains(&val) {
            return Err(Bip3Error(format!(
                "FUSECTRL write {val:#010x} is outside the whitelist \
                 0x04000000/0x04000003/0x00000000 (CMD_WRITE=2 burns OTP) - refusing"
            )));
        }
        return Ok(());
    }
    if FUSECTRL_FORBIDDEN.contains(&core) {
        return Err(Bip3Error(format!(
            "write {addr:#010x} targets forbidden OTP register {core:#010x} \
             (FUSEADDR/FUSEWDATA/FUSETIME_*) - refusing"
        )));
    }
    Ok(())
}

fn bip3_push_zm(out: &mut Vec<u8>, reg: u32, val: u32) {
    out.push(0x7A);
    out.extend_from_slice(&reg.to_le_bytes());
    out.extend_from_slice(&val.to_le_bytes());
}

fn bip3_push_seq(out: &mut Vec<u8>, base: u32, values: &[u32]) {
    out.push(0x58);
    out.extend_from_slice(&base.to_le_bytes());
    out.push(values.len() as u8);
    for v in values {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

fn bip3_emit_writes(out: &mut Vec<u8>, writes: &[(u32, u32)], compact: bool, max_seq: usize) {
    let mut i = 0usize;
    while i < writes.len() {
        if compact {
            let mut run = 1usize;
            while i + run < writes.len() && run < max_seq {
                if writes[i + run - 1].0.checked_add(4) == Some(writes[i + run].0) {
                    run += 1;
                } else {
                    break;
                }
            }
            if run >= 2 {
                let vals: Vec<u32> = writes[i..i + run].iter().map(|(_, v)| *v).collect();
                bip3_push_seq(out, writes[i].0, &vals);
                i += run;
                continue;
            }
        }
        bip3_push_zm(out, writes[i].0, writes[i].1);
        i += 1;
    }
}

/// Build a generic BIP3 payload from `spec`. Every arbitrary write and every
/// shadow restore is validated by `validate_payload_write` before emitting
/// any bytes. Returns the raw instruction stream (no trailing `0x71 DONE`;
/// the ROM patcher adds its CALL/DONE seams, matching the existing unlock
/// payload builders).
pub fn build_bip3_payload(spec: &Bip3PayloadSpec) -> Result<Vec<u8>, Bip3Error> {
    if let Some(_sh) = &spec.shadows {
        for a in &spec.skip_shadow_addrs {
            if !UNLOCK_SHADOWS.contains(a) {
                return Err(Bip3Error(format!(
                    "skip_shadow {a:#010x} is not one of the eight Row 0/1 shadows"
                )));
            }
        }
    } else if !spec.skip_shadow_addrs.is_empty() {
        return Err(Bip3Error(
            "skip_shadow requires --shadows <8 values>".to_string(),
        ));
    }
    if spec.writes.is_empty() && spec.shadows.is_none() && !spec.zero_sense {
        return Err(Bip3Error(
            "payload has no writes: pass --writes and/or --shadows (or --zero-sense)".to_string(),
        ));
    }
    if !(2..=255).contains(&spec.max_seq_values) {
        return Err(Bip3Error(format!(
            "max_seq_values must be 2..=255 (got {})",
            spec.max_seq_values
        )));
    }
    if spec.shadows.is_some() {
        for (addr, _) in &spec.writes {
            let base = addr & !0x0000_0003;
            if UNLOCK_SHADOWS.contains(&base) && !spec.skip_shadow_addrs.contains(&base) {
                return Err(Bip3Error(format!(
                    "write {addr:#010x} collides with the stock shadow restore; \
                     pass --skip-shadow {base:#010x} to keep the caller value"
                )));
            }
        }
    }
    let mut out = Vec::new();
    if spec.zero_sense {
        bip3_push_zm(&mut out, FUSECTRL, 0x0400_0000);
        bip3_push_zm(&mut out, FUSECTRL, 0x0400_0003);
        out.extend_from_slice(&[0x74, 0x88, 0x13]); // 5000 us little-endian (0x1388)
        bip3_push_zm(&mut out, FUSECTRL, 0x0000_0000);
        out.extend_from_slice(&[0x74, 0x88, 0x13]);
    }
    if spec.en_sw {
        bip3_push_zm(&mut out, EN_SW_OVERRIDE, 1);
    }
    let mut writes = spec.writes.clone();
    if let Some(shadows) = spec.shadows {
        for (i, addr) in UNLOCK_SHADOWS.iter().enumerate() {
            if spec.skip_shadow_addrs.contains(addr) {
                continue;
            }
            writes.push((*addr, shadows[i]));
        }
    }
    for (addr, val) in &writes {
        validate_payload_write(*addr, *val)?;
    }
    bip3_emit_writes(&mut out, &writes, spec.compact, spec.max_seq_values as usize);
    Ok(out)
}

// ---------------------------------------------------------------------------
// Free 0x71 padding fitting (mirrors the ssdiag ROM patcher placement)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct PayloadFit {
    pub entry: usize,
    /// Provably free 0x71 runs, largest first (same order as the patcher).
    pub runs: Vec<(usize, usize)>,
    /// (rom offset, payload offset, length) per CALL/DONE seam chunk.
    pub placements: Vec<(usize, usize, usize)>,
    /// Raw free bytes across all runs (before the 4-byte seam per chunk).
    pub free_bytes: usize,
}

impl PayloadFit {
    /// Upper bound on payload bytes the runs can hold (4 seam bytes per run).
    pub fn usable_bytes(&self) -> usize {
        self.runs
            .iter()
            .map(|(s, e)| e.saturating_sub(*s).saturating_sub(4))
            .sum()
    }

    pub fn chunks(&self) -> usize {
        self.placements.len()
    }
}

/// Measure whether `payload` fits into the free `0x71` padding of a
/// Pascal/Maxwell VBIOS using the same placement rules as the ssdiag ROM
/// patcher: walk the main BIT 'I' script plus every other script-table entry,
/// scan provably-free 0x71 runs (>= 8 B), reserve 4 bytes per run for the
/// CALL+DONE seam, and split only on BIP3 instruction boundaries. This is an
/// offline capacity check only; it does not patch or write anything.
pub fn fit_payload_in_rom(
    rom: &[u8],
    entry: Option<usize>,
    ram_group_count: usize,
    payload: &[u8],
) -> Result<PayloadFit, Bip3Error> {
    let structs = devinit_structs(rom)
        .ok_or_else(|| Bip3Error("no BIT 'I' (devinit) token or empty script table".into()))?;
    let entry = entry.unwrap_or(structs.scripts[0]);
    let main = walk(rom, entry, ram_group_count)?;
    let mut spans: Vec<(usize, usize)> = main
        .steps
        .values()
        .map(|s| (s.off, s.off + s.size))
        .collect();
    let mut targets = main.targets.clone();
    for &s in &structs.scripts {
        if s == entry {
            continue;
        }
        let sub = walk(rom, s, ram_group_count)?;
        spans.extend(sub.steps.values().map(|st| (st.off, st.off + st.size)));
        targets.extend(sub.targets.iter().copied());
    }
    spans.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (s, e) in spans {
        if let Some(last) = merged.last_mut() {
            if s <= last.1 {
                last.1 = last.1.max(e);
                continue;
            }
        }
        merged.push((s, e));
    }
    let covered = |off: usize| -> bool {
        let idx = merged.partition_point(|&(s, _)| s <= off);
        idx > 0 && off < merged[idx - 1].1
    };
    let max_off = main
        .steps
        .values()
        .map(|s| s.off + s.size)
        .max()
        .unwrap_or(0);
    let hi = rom.len().min(max_off + 0x200);
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut i = entry;
    while i < hi {
        if rom[i] == 0x71 && !covered(i) && !targets.contains(&i) {
            let mut j = i;
            while j < hi && rom[j] == 0x71 && !covered(j) && !targets.contains(&j) {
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
    let free_bytes = runs.iter().map(|(s, e)| e - s).sum();

    let mut boundaries: Vec<usize> = Vec::new();
    let mut boff = 0usize;
    while boff < payload.len() {
        let st = decode_step(payload, boff, 1)
            .map_err(|e| Bip3Error(format!("payload decode at {boff:#x}: {e}")))?;
        if !matches!(st.kind, Kind::Write | Kind::Rmw | Kind::Delay) {
            return Err(Bip3Error(format!(
                "payload instruction {} at {boff:#x} is not a write/delay; cannot split",
                st.name
            )));
        }
        boff += st.size;
        boundaries.push(boff);
    }
    let mut placements: Vec<(usize, usize, usize)> = Vec::new();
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
        let Some(take_end) = take_end else { continue };
        placements.push((*start, pos, take_end - pos));
        pos = take_end;
    }
    if pos < payload.len() {
        let caps: Vec<String> = runs
            .iter()
            .map(|(s, e)| format!("{s:#x}..{e:#x} ({} B)", e - s))
            .collect();
        return Err(Bip3Error(format!(
            "not enough free padding for the {}-byte payload (placed {pos}; \
             provably free 0x71 runs: {})",
            payload.len(),
            if caps.is_empty() {
                "none".to_string()
            } else {
                caps.join(", ")
            }
        )));
    }
    for (start, _, _) in &placements {
        if *start > 0xFFFF {
            return Err(Bip3Error(format!(
                "patch address {start:#x} exceeds the 16-bit BIP3 CALL/JUMP target range"
            )));
        }
    }
    Ok(PayloadFit {
        entry,
        runs,
        placements,
        free_bytes,
    })
}

// ---------------------------------------------------------------------------
// tests：合成 ROM（无任何 NVIDIA 字节入库）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn zm_bytes(reg: u32, val: u32) -> Vec<u8> {
        let mut v = vec![0x7A];
        v.extend_from_slice(&reg.to_le_bytes());
        v.extend_from_slice(&val.to_le_bytes());
        v
    }

    fn call_bytes(target: u16) -> Vec<u8> {
        let mut v = vec![0x5B];
        v.extend_from_slice(&target.to_le_bytes());
        v
    }

    /// 最小合成脚本：入口 stub（CALL 主子程序 + CALL no-op + DONE×2）、
    /// 主子程序（两写一延时）、no-op 目标与两段 0x71 padding。
    fn synth_script() -> (Vec<u8>, usize, usize, usize) {
        let mut rom: Vec<u8> = std::iter::repeat(0x71).take(0x10).collect();
        let entry = 0x10;
        let sub: u16 = 0x30;
        let noop_target: u16 = 0x50;
        // stub: CALL sub; CALL noop; DONE DONE = 3+3+1+1
        rom.extend(call_bytes(sub));
        rom.extend(call_bytes(noop_target));
        rom.push(0x71);
        rom.push(0x71);
        assert_eq!(rom.len(), 0x18);
        // 0x18..0x30: padding（无覆盖、无目标 → 可补丁区）
        while rom.len() < sub as usize {
            rom.push(0x71);
        }
        // 0x30: sub = zm + time + zm + DONE
        let body = sub as usize;
        rom.extend(zm_bytes(0x0010_0C00, 0xDEAD_BEEF));
        let mut d = vec![0x74];
        d.extend_from_slice(&100u16.to_le_bytes());
        rom.extend(d);
        rom.extend(zm_bytes(0x0011_8340, 5));
        rom.push(0x71);
        assert_eq!(rom.len(), 0x46);
        // 0x46..0x50 padding
        while rom.len() < noop_target as usize {
            rom.push(0x71);
        }
        // 0x50: noop target = single DONE
        rom.push(0x71);
        // 0x51..0x60: more padding
        rom.extend(std::iter::repeat(0x71).take(0x0F));
        (rom, entry, body, noop_target as usize)
    }

    #[test]
    fn decode_zm_reg_roundtrip() {
        let b = zm_bytes(0x0018_3A40, 0x1234_5678);
        let st = decode_step(&b, 0, 1).unwrap();
        assert_eq!(st.name, "ZM_REG");
        assert_eq!(st.size, 9);
        assert_eq!(st.reg, Some(0x0018_3A40));
        assert_eq!(st.data, Some(0x1234_5678));
        assert_eq!(st.kind, Kind::Write);
        assert_eq!(st.prov, Prov::Verified);
    }

    #[test]
    fn decode_call_jump_done() {
        let b = call_bytes(0x85BA);
        let st = decode_step(&b, 0, 1).unwrap();
        assert_eq!(st.name, "SUB_DIRECT");
        assert_eq!(st.target, Some(0x85BA));
        assert_eq!(st.size, 3);
        let d = decode_step(&[0x71], 0, 1).unwrap();
        assert_eq!((d.name, d.size), ("DONE", 1));
        let j = decode_step(&[0x5C, 0x30, 0x00], 0, 1).unwrap();
        assert_eq!((j.name, j.target.unwrap()), ("JUMP", 0x30));
    }

    #[test]
    fn decode_unknown_refuses() {
        assert!(decode_step(&[0x00], 0, 1).is_err());
        assert!(decode_step(&[0xFF], 0, 1).is_err());
    }

    #[test]
    fn walk_follows_stub_and_collects_writes() {
        let (rom, entry, body, noop) = synth_script();
        let rep = walk(&rom, entry, 1).unwrap();
        // 子程序里的两写都可达
        assert!(rep
            .writes
            .iter()
            .any(|(_, a, v, rmw)| *a == 0x0010_0C00 && *v == Some(0xDEAD_BEEF) && !rmw));
        assert!(rep.writes.iter().any(|(_, a, _, _)| *a == 0x0011_8340));
        assert!(rep.targets.contains(&body));
        assert!(rep.targets.contains(&noop));
        // 子程序里的 ZM×2 与 TIME 都被解码
        assert_eq!(rep.histogram.get("ZM_REG"), Some(&2));
        assert_eq!(rep.histogram.get("TIME"), Some(&1));
        assert!(rep.steps.contains_key(&body));
    }

    #[test]
    fn covered_and_free_padding() {
        let (rom, entry, body, _noop) = synth_script();
        let rep = walk(&rom, entry, 1).unwrap();
        assert!(rep.covered(entry));
        assert!(rep.covered(body));
        // 0x18..0x30 padding 未覆盖且非目标 → 可补丁
        assert!(!rep.covered(0x20));
        assert!(!rep.targets.contains(&0x20));
    }

    #[test]
    fn fuse_gate_accepts_whitelist_and_refuses_burn() {
        let good = vec![
            ("ZM_REG", FUSECTRL, Some(0x0400_0000), false),
            ("ZM_REG", FUSECTRL, Some(0x0400_0003), false),
            ("ZM_REG", FUSECTRL, Some(0x0000_0000), false),
            ("ZM_REG", EN_SW_OVERRIDE, Some(1), false),
            ("ZM_REG", OPT_TPC_DISABLE, Some(0), false),
            ("ZM_REG", OPT_NVENC_DISABLE, Some(0), false),
            ("ZM_REG", UNLOCK_SHADOWS[3], Some(1), false),
        ];
        assert!(fuse_gate(&good).is_empty(), "violations: {:?}", fuse_gate(&good));
        // CMD_WRITE=2（永久烧录）必须拒
        let burn = vec![("ZM_REG", FUSECTRL, Some(0x0400_0002), false)];
        assert!(!fuse_gate(&burn).is_empty());
        let wdata = vec![("ZM_REG", 0x0002_100C, Some(1), false)];
        assert!(!fuse_gate(&wdata).is_empty());
        let stranger = vec![("NV_REG", 0x0002_1500, Some(1), true)];
        assert!(!fuse_gate(&stranger).is_empty());
    }

    #[test]
    fn payload_bytes_shape_matches_pr653() {
        let shadows = [1u32, 1, 4, 1, 1, 1, 1, 1]; // GP106 PR 卡 stock
        let p = unlock_payload_bytes(&shadows);
        // 13 写 ×9 + 2 延时 ×3 = 117
        assert_eq!(p.len(), 13 * 9 + 2 * 3);
        // 首 9 字节：ZM FUSECTRL 0x04000000
        assert_eq!(&p[..9], &zm_bytes(FUSECTRL, 0x0400_0000)[..]);
        // 第 4 步是 TIME 5000us（5 ms）
        assert_eq!(&p[18..21], &[0x74, 0x88, 0x13]);
        // 末 9 字节：最后一只影子恢复
        assert_eq!(&p[p.len() - 9..], &zm_bytes(UNLOCK_SHADOWS[7], 1)[..]);
        // 全部写值过熔丝门
        let writes: Vec<_> = {
            let mut v = Vec::new();
            let mut i = 0usize;
            while i < p.len() {
                let st = decode_step(&p, i, 1).unwrap();
                if matches!(st.kind, Kind::Write | Kind::Rmw) {
                    v.push((st.name, st.reg.unwrap(), st.data, matches!(st.kind, Kind::Rmw)));
                }
                i += st.size;
            }
            v
        };
        assert_eq!(writes.len(), 13);
        assert!(fuse_gate(&writes).is_empty(), "payload must pass the fuse gate");
    }

    #[test]
    fn payload_nvenc_compact_fits_gp104_slots() {
        let shadows = [1u32, 1, 4, 1, 1, 1, 1, 1];
        let p = unlock_payload_bytes_full(&shadows, 0x1f, Some(0));
        // 3 FUSECTRL + 2 sleep + EN_SW + OPT_TPC + OPT_NVENC + 4 zm shadows
        // (60 B) + 0x58 sequence for the last four consecutive shadows (22 B)
        assert_eq!(p.len(), 118);
        assert_eq!(p[p.len() - 22], 0x58);
        let mut rom = vec![0x71u8; 0x10];
        rom.extend_from_slice(&p);
        rom.push(0x71);
        let rep = walk(&rom, 0x10, 1).unwrap();
        let writes = rep.writes;
        assert_eq!(writes.len(), 14); // 0x58 expands to four shadow writes
        assert!(writes.iter().any(|w| w.1 == OPT_NVENC_DISABLE && w.2 == Some(0)));
        assert!(fuse_gate(&writes).is_empty(), "nvenc payload must pass the fuse gate");
    }

    #[test]
    fn fuse_gate_accepts_gp104_gpc_surface_and_refuses_unlisted_neighbour() {
        let good = vec![
            ("ZM_REG_SEQUENCE", OPT_GPC_DISABLE, Some(0), false),
            ("ZM_REG_SEQUENCE", OPT_TPC_DISABLE, Some(0), false),
            ("ZM_REG_SEQUENCE", OPT_GPC_DISABLE_CP, Some(0), false),
            ("ZM_REG_SEQUENCE", OPT_TPC_DISABLE_CP, Some(0), false),
            ("ZM_REG_SEQUENCE", OPT_PES_DISABLE, Some(0), false),
            ("ZM_REG_SEQUENCE", OPT_PES_DISABLE_CP, Some(0), false),
        ];
        assert!(fuse_gate(&good).is_empty(), "violations: {:?}", fuse_gate(&good));
        // 0x58 sequence starting at an allowed register and crossing into the
        // neighboring read-only DEFECTIVE register must be refused on the
        // second address (OPT_PES_DISABLE_CP -> OPT_PES_DEFECTIVE).
        let body = {
            let mut v = vec![0x58];
            v.extend_from_slice(&OPT_PES_DISABLE_CP.to_le_bytes());
            v.push(2);
            v.extend_from_slice(&0u32.to_le_bytes());
            v.extend_from_slice(&0u32.to_le_bytes());
            v
        };
        let mut rom = vec![0x71u8; 0x10];
        rom.extend_from_slice(&body);
        rom.push(0x71);
        let rep = walk(&rom, 0x10, 1).unwrap();
        assert!(fuse_gate(&rep.writes).iter().any(|s| s.contains("0x00021698")));
        // defective registers are read-only / never written by the payload.
        assert!(!fuse_gate(&[("ZM_REG", OPT_GPC_DEFECTIVE, Some(0), false)]).is_empty());
        assert!(!fuse_gate(&[("ZM_REG", OPT_PES_DEFECTIVE, Some(0), false)]).is_empty());
    }

    #[test]
    fn payload_gpc_release_pairs_and_capacity() {
        let shadows = [1u32, 1, 4, 1, 1, 1, 1, 1];
        let w = GpcReleaseValues {
            opt_gpc_disable: 0,
            opt_tpc_disable: 0,
            opt_gpc_disable_cp: 0,
            opt_tpc_disable_cp: 0,
            opt_pes_disable: 0,
            opt_pes_disable_cp: 0,
            opt_nvenc_disable: None,
        };
        let p = unlock_payload_bytes_gpc_release(&shadows, &w);
        // 33 FUSECTRL/sleep + 9 EN_SW + 3*14 pairs + 58 compact shadows = 142
        assert_eq!(p.len(), 142);
        // The three pair sequences start at the documented contiguous bases.
        let mut off = 0usize;
        let mut seqs = Vec::new();
        let mut writes = Vec::new();
        while off < p.len() {
            let st = decode_step(&p, off, 1).unwrap();
            assert!(matches!(st.kind, Kind::Write | Kind::Delay), "unexpected {}", st.name);
            if st.op == 0x58 {
                seqs.push((st.reg.unwrap(), st.values.clone(), st.size));
            }
            if matches!(st.kind, Kind::Write) {
                if st.op == 0x58 {
                    for (i, v) in st.values.iter().enumerate() {
                        writes.push((st.name, st.reg.unwrap() + 4 * i as u32, Some(*v), false));
                    }
                } else {
                    writes.push((st.name, st.reg.unwrap(), st.data, false));
                }
            }
            off += st.size;
        }
        assert_eq!(off, p.len(), "payload must end on an instruction boundary");
        assert_eq!(
            seqs.iter().map(|(r, v, s)| (*r, v.len(), *s)).collect::<Vec<_>>(),
            vec![
                (OPT_GPC_DISABLE, 2, 14),
                (OPT_GPC_DISABLE_CP, 2, 14),
                (OPT_PES_DISABLE, 2, 14),
                (UNLOCK_SHADOWS[4], 4, 22),
            ]
        );
        assert!(fuse_gate(&writes).is_empty(), "violations: {:?}", fuse_gate(&writes));
        // NVENC adds one 9-byte ZM_REG write: 151 B (needs 3 chunks on GP104).
        let w_nv = GpcReleaseValues { opt_nvenc_disable: Some(0), ..w };
        let p_nv = unlock_payload_bytes_gpc_release(&shadows, &w_nv);
        assert_eq!(p_nv.len(), 151);
        // Non-zero planned values are carried verbatim through the pairs.
        let w_val = GpcReleaseValues {
            opt_gpc_disable: 0x1,
            opt_tpc_disable: 0x1f,
            opt_gpc_disable_cp: 0x1,
            opt_tpc_disable_cp: 0x1f,
            opt_pes_disable: 0x7,
            opt_pes_disable_cp: 0x7,
            opt_nvenc_disable: None,
        };
        let pv = unlock_payload_bytes_gpc_release(&shadows, &w_val);
        let mut rom = vec![0x71u8; 0x10];
        rom.extend_from_slice(&pv);
        rom.push(0x71);
        let rep = walk(&rom, 0x10, 1).unwrap();
        for (addr, val) in [
            (OPT_GPC_DISABLE, 0x1),
            (OPT_TPC_DISABLE, 0x1f),
            (OPT_GPC_DISABLE_CP, 0x1),
            (OPT_TPC_DISABLE_CP, 0x1f),
            (OPT_PES_DISABLE, 0x7),
            (OPT_PES_DISABLE_CP, 0x7),
        ] {
            assert!(rep.writes.iter().any(|(_, a, v, _)| *a == addr && *v == Some(val)),
                    "missing write {addr:#x}={val:#x}");
        }
        assert!(fuse_gate(&rep.writes).is_empty());
        // GP100 policy: read-only 0x211f8 shadow write omitted -> 133 B
        // (142 B with NVENC), and the omit is visible in the walk.
        let p_gp100 =
            unlock_payload_bytes_gpc_release_with_shadow_policy(&shadows, &w_val, true);
        assert_eq!(p_gp100.len(), 133);
        let w_gp100_nv = GpcReleaseValues { opt_nvenc_disable: Some(0), ..w_val };
        let p_gp100_nv = unlock_payload_bytes_gpc_release_with_shadow_policy(
            &shadows, &w_gp100_nv, true,
        );
        assert_eq!(p_gp100_nv.len(), 142);
        let mut rom100 = vec![0x71u8; 0x10];
        rom100.extend_from_slice(&p_gp100);
        rom100.push(0x71);
        let rep100 = walk(&rom100, 0x10, 1).unwrap();
        assert!(rep100.writes.iter().all(|(_, a, _, _)| *a != UNLOCK_SHADOWS[0]));
        assert!(rep100.writes.iter().any(|(_, a, v, _)| *a == UNLOCK_SHADOWS[1] && *v == Some(1)));
        assert!(fuse_gate(&rep100.writes).is_empty());
    }

    #[test]
    fn payload_two_pass_stage1_stage2_sizes_and_writes() {
        let shadows = [1u32, 1, 4, 1, 1, 1, 1, 1];
        let p1 = unlock_payload_bytes_two_pass_stage1(&shadows, 0, false);
        // 33 zero-sense + 9 EN_SW + 9 NVENC + 36 head shadows + 22 compact = 109
        assert_eq!(p1.len(), 109);
        assert!(p1.len() <= 123, "must fit P4000 100+31 B slots after seams");
        let p1_gp100 = unlock_payload_bytes_two_pass_stage1(&shadows, 0, true);
        assert_eq!(p1_gp100.len(), 100);
        let w = GpcReleaseValues {
            opt_gpc_disable: 0,
            opt_tpc_disable: 0,
            opt_gpc_disable_cp: 0,
            opt_tpc_disable_cp: 0,
            opt_pes_disable: 0,
            opt_pes_disable_cp: 0,
            opt_nvenc_disable: Some(0),
        };
        let p2 = unlock_payload_bytes_two_pass_stage2(0, Some(&w), Some(0));
        // 9 EN_SW + 14*3 pairs + 9 NVENC = 60
        assert_eq!(p2.len(), 60);
        assert!(p2.len() <= 100, "pass 2 must fit one P4000 100 B slot");
        let p2_nosurface = unlock_payload_bytes_two_pass_stage2(0, None, Some(0));
        assert_eq!(p2_nosurface.len(), 27);
        for (label, payload) in [("p1", &p1), ("p1_gp100", &p1_gp100), ("p2", &p2), ("p2_nosurface", &p2_nosurface)] {
            let mut rom = vec![0x71u8; 0x10];
            rom.extend_from_slice(payload);
            rom.push(0x71);
            let rep = walk(&rom, 0x10, 1).unwrap();
            assert!(fuse_gate(&rep.writes).is_empty(), "{label}: {:?}", fuse_gate(&rep.writes));
        }
        // Pass 2 must not contain any zero-sense or shadow writes.
        let mut rom = vec![0x71u8; 0x10];
        rom.extend_from_slice(&p2);
        rom.push(0x71);
        let rep = walk(&rom, 0x10, 1).unwrap();
        assert!(rep.writes.iter().all(|(_, a, _, _)| *a != FUSECTRL
            && !UNLOCK_SHADOWS.contains(a)));
    }

    #[test]
    fn bit_i_structures_located() {
        // 合成最小 BIT：header@0x200，'I' token entry，I data@0x85B9 形状
        let mut rom = vec![0u8; 0x8700];
        let bit = 0x200;
        rom[bit..bit + 6].copy_from_slice(&[0xFF, 0xB8, b'B', b'I', b'T', 0x00]);
        let hs = 12usize;
        rom[bit + 8] = hs as u8;
        rom[bit + 9] = 6; // stride
        rom[bit + 10] = 1; // one token
        // token: id='I' rev=1 len=0x28 off=0x85B9
        let e = bit + hs;
        rom[e] = b'I';
        rom[e + 1] = 1;
        rom[e + 2..e + 4].copy_from_slice(&0x28u16.to_le_bytes());
        rom[e + 4..e + 6].copy_from_slice(&0x85B9u16.to_le_bytes());
        // I data: script_table=0x8600, cond=0
        let idata = 0x85B9;
        rom[idata..idata + 2].copy_from_slice(&0x8600u16.to_le_bytes());
        // script table: entry[0]=0x85E1, then 0
        rom[0x8600..0x8602].copy_from_slice(&0x85E1u16.to_le_bytes());
        rom[0x8602..0x8604].copy_from_slice(&0u16.to_le_bytes());
        // entry stub at 0x85E1: CALL 0x8604 + DONE；no-op 目标 0x8604 = 单 DONE
        rom[0x85E1..0x85E4].copy_from_slice(&call_bytes(0x8604)[..]);
        rom[0x85E4] = 0x71;
        rom[0x8604] = 0x71;
        // checksum 修零
        let mut s = 0u8;
        for i in bit..bit + hs {
            s = s.wrapping_add(rom[i]);
        }
        rom[bit + hs - 1] = s.wrapping_neg();
        let st = devinit_structs(&rom).expect("BIT I located");
        assert_eq!(st.data, 0x85B9);
        assert_eq!(st.scripts, vec![0x85E1]);
        let rep = walk(&rom, 0x85E1, 1).unwrap();
        assert_eq!(rep.histogram.get("SUB_DIRECT"), Some(&1));
    }

    #[test]
    fn decode_sizes_match_nouveau() {
        let pll2 = [0x4B, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(decode_step(&pll2, 0, 1).unwrap().size, 9);
        let i2c = [0x9A, 0, 0, 0, 0, 0, 0];
        assert_eq!(decode_step(&i2c, 0, 1).unwrap().size, 7);
        let aa = [0xAA, 0, 0, 0];
        let st_aa = decode_step(&aa, 0, 1).unwrap();
        assert_eq!((st_aa.size, st_aa.kind), (4, Kind::Noop));
        // 0x34 IO_RESTRICT_PLL: count at +7, 2-byte entries -> 12 + 2*n
        let mut b = vec![0u8; 16];
        b[0] = 0x34;
        b[7] = 2;
        let st = decode_step(&b, 0, 1).unwrap();
        assert_eq!((st.name, st.size, st.kind), ("IO_RESTRICT_PLL", 16, Kind::Table));
        // 0x49 INDEX_ADDRESS_LATCHED: count at +17, 2-byte entries -> 18 + 2*n
        let mut b49 = vec![0u8; 20];
        b49[0] = 0x49;
        b49[17] = 1;
        assert_eq!(decode_step(&b49, 0, 1).unwrap().size, 20);
        // 1-byte / 2-byte ops truncated at the rom end refuse cleanly
        assert!(decode_step(&[0x33], 0, 1).is_err());
        assert!(decode_step(&[0x75], 0, 1).is_err());
        assert!(decode_step(&[0x7A, 0, 0], 0, 1).is_err());
        assert!(decode_step(&[0xAA, 0, 0], 0, 1).is_err());
    }

    #[test]
    fn walk_expands_multi_write_ops_and_indirect() {
        let mut rom = vec![0x71u8; 0x10];
        rom.push(0x58);
        rom.extend_from_slice(&0x0011_8340u32.to_le_bytes());
        rom.push(2);
        rom.extend_from_slice(&0x1111_1111u32.to_le_bytes());
        rom.extend_from_slice(&0x2222_2222u32.to_le_bytes());
        rom.push(0x91);
        rom.extend_from_slice(&0x0011_8350u32.to_le_bytes());
        rom.push(2);
        rom.extend_from_slice(&0xAAAA_AAAAu32.to_le_bytes());
        rom.extend_from_slice(&0xBBBB_BBBBu32.to_le_bytes());
        rom.push(0x5A);
        rom.extend_from_slice(&0x0011_8360u32.to_le_bytes());
        rom.extend_from_slice(&0x0080u16.to_le_bytes());
        rom.push(0x71);
        rom.resize(0x80, 0);
        rom.extend_from_slice(&0xDEAD_BEEFu32.to_le_bytes());
        let w = walk(&rom, 0x10, 1).unwrap();
        assert!(w.writes.iter().any(|&(_, a, v, _)| a == 0x0011_8340 && v == Some(0x1111_1111)));
        assert!(w.writes.iter().any(|&(_, a, v, _)| a == 0x0011_8344 && v == Some(0x2222_2222)));
        assert!(w.writes.iter().any(|&(_, a, v, _)| a == 0x0011_8350 && v == Some(0xAAAA_AAAA)));
        assert!(w.writes.iter().any(|&(_, a, v, _)| a == 0x0011_8350 && v == Some(0xBBBB_BBBB)));
        assert!(!w.writes.iter().any(|&(_, a, _, _)| a == 0x0011_8354));
        assert!(w.writes.iter().any(|&(_, a, v, _)| a == 0x0011_8360 && v == Some(0xDEAD_BEEF)));
    }

    #[test]
    fn fuse_gate_refuses_rmw_and_indirect_fusectrl() {
        let rmw = vec![("NV_REG", FUSECTRL, Some(0x0400_0000), true)];
        assert!(!fuse_gate(&rmw).is_empty());
        let none = vec![("COPY_NV_REG", FUSECTRL, None, true)];
        assert!(!fuse_gate(&none).is_empty());
        // init_nvreg low-bit mask and flag-mangled encodings must not bypass.
        assert!(!fuse_gate(&[("ZM_REG", 0x8002_1000, Some(0x0400_0002), false)]).is_empty());
        assert!(!fuse_gate(&[("ZM_REG", FUSECTRL | 1, Some(0x0400_0002), false)]).is_empty());
        assert!(!fuse_gate(&[("ZM_REG", 0x0002_100D, Some(1), false)]).is_empty());
        assert!(fuse_gate(&[("ZM_REG", 0x6800_0000, Some(1), false)]).is_empty());
        // 0x58 sequence reaching FUSECTRL via its second address is seen
        let mut rom = vec![0x71u8; 0x10];
        rom.push(0x58);
        rom.extend_from_slice(&(FUSECTRL - 4).to_le_bytes());
        rom.push(2);
        rom.extend_from_slice(&0u32.to_le_bytes());
        rom.extend_from_slice(&0x0400_0002u32.to_le_bytes());
        rom.push(0x71);
        let w = walk(&rom, 0x10, 1).unwrap();
        assert!(!fuse_gate(&w.writes).is_empty());
    }

    #[test]
    fn walk_expands_macro_table_write() {
        let mut rom = vec![0u8; 0x500];
        // BIT header at 0x200: one 'I' token (v1, len 0x1c, data 0x300)
        rom[0x200..0x206].copy_from_slice(&[0xFF, 0xB8, b'B', b'I', b'T', 0]);
        rom[0x208] = 12;
        rom[0x209] = 6;
        rom[0x20A] = 1;
        rom[0x20C] = b'I';
        rom[0x20D] = 1;
        rom[0x20E..0x210].copy_from_slice(&0x1Cu16.to_le_bytes());
        rom[0x210..0x212].copy_from_slice(&0x300u16.to_le_bytes());
        let sum: u8 = rom[0x200..0x20B].iter().fold(0u8, |a, &b| a.wrapping_add(b));
        rom[0x20B] = 0u8.wrapping_sub(sum);
        // BIT 'I' data +0x04 = macro table 0x400; entry 0 -> FUSEWDATA=1
        rom[0x304..0x306].copy_from_slice(&0x400u16.to_le_bytes());
        rom[0x400..0x404].copy_from_slice(&0x0002_100Cu32.to_le_bytes());
        rom[0x404..0x408].copy_from_slice(&1u32.to_le_bytes());
        // script at 0x10: MACRO 0 ; DONE
        rom[0x10] = 0x6F;
        rom[0x11] = 0;
        rom[0x12] = 0x71;
        let w = walk(&rom, 0x10, 1).unwrap();
        assert!(w.writes.iter().any(|&(n, a, v, _)| n == "MACRO" && a == 0x0002_100C && v == Some(1)));
        assert!(!fuse_gate(&w.writes).is_empty());
    }

    #[test]
    fn walk_rejects_overlapping_target() {
        let mut rom = vec![0x71u8; 0x10];
        rom.extend(call_bytes(0));
        rom.push(0x71);
        let start = rom.len();
        rom.extend(zm_bytes(0x0011_8340, 1));
        rom.push(0x71);
        let t = (start + 4) as u16; // land inside the 9-byte ZM_REG
        rom[0x11..0x13].copy_from_slice(&t.to_le_bytes());
        assert!(walk(&rom, 0x10, 1).is_err());
    }

    #[test]
    fn walk_decodes_pascal_pmu_extended_opcodes() {
        let mut rom = vec![0u8; 0x10];
        // 0xaf: 2 rows x 3 regs, values 1..6 row-major
        rom.extend_from_slice(&[0xAF, 2, 3]);
        for a in [0x984918u32, 0x98491C, 0x984920] {
            rom.extend_from_slice(&a.to_le_bytes());
        }
        for v in 1u32..=6 {
            rom.extend_from_slice(&v.to_le_bytes());
        }
        // 0xac: 13-byte read-only inline condition
        rom.push(0xAC);
        rom.extend_from_slice(&0x21C1Cu32.to_le_bytes());
        rom.extend_from_slice(&0x3Fu32.to_le_bytes());
        rom.extend_from_slice(&0x20u32.to_le_bytes());
        // 0x9e: 1-byte no-write opcode, then DONE
        rom.extend_from_slice(&[0x9E, 0x71]);
        let w = walk(&rom, 0x10, 1).unwrap();
        assert_eq!(w.steps[&0x10].name, "ZM_REG_TABLE");
        assert_eq!(w.steps[&0x10].size, 39);
        assert_eq!(w.steps[&0x10].regs, vec![0x984918, 0x98491C, 0x984920]);
        assert_eq!(w.steps[&0x37].name, "COND_NV_REG");
        assert_eq!(w.steps[&0x37].size, 13);
        assert_eq!(w.steps[&0x37].kind, Kind::Cond);
        assert_eq!(w.steps[&0x44].name, "OP_9E");
        assert_eq!(w.steps[&0x44].size, 1);
        assert_eq!(w.writes, vec![
            ("ZM_REG_TABLE", 0x984918, Some(1), false),
            ("ZM_REG_TABLE", 0x98491C, Some(2), false),
            ("ZM_REG_TABLE", 0x984920, Some(3), false),
            ("ZM_REG_TABLE", 0x984918, Some(4), false),
            ("ZM_REG_TABLE", 0x98491C, Some(5), false),
            ("ZM_REG_TABLE", 0x984920, Some(6), false),
        ]);
        // table write targeting FUSECTRL with CMD_WRITE must fail the gate
        let mut bad = vec![0u8; 0x10];
        bad.extend_from_slice(&[0xAF, 1, 2]);
        bad.extend_from_slice(&FUSECTRL.to_le_bytes());
        bad.extend_from_slice(&0x200u32.to_le_bytes());
        bad.extend_from_slice(&0x0400_0002u32.to_le_bytes());
        bad.extend_from_slice(&0x0400_0000u32.to_le_bytes());
        bad.push(0x71);
        let wb = walk(&bad, 0x10, 1).unwrap();
        assert!(!fuse_gate(&wb.writes).is_empty());
    }

    #[test]
    fn fuse_gate_baseline_allows_only_unchanged_stock_writes() {
        let stock = vec![
            ("ZM_REG_SEQUENCE", 0x0002_19FC, Some(0x1111_1111), false),
            ("NV_REG", 0x0002_1800, None, true),
        ];
        let baseline = fuse_baseline(&stock);
        assert!(fuse_gate_with_baseline(&stock, &baseline).is_empty());
        assert!(fuse_gate_with_baseline(
            &[("ZM_REG_SEQUENCE", 0x0002_19FC, Some(0x1111_1111), false)],
            &baseline
        ).is_empty());
        assert!(!fuse_gate_with_baseline(
            &[("ZM_REG_SEQUENCE", 0x0002_19FC, Some(0x2222_2222), false)],
            &baseline
        ).is_empty());
        assert!(!fuse_gate_with_baseline(
            &[("ZM_REG_SEQUENCE", 0x0002_19F8, Some(0x1111_1111), false)],
            &baseline
        ).is_empty());
        assert!(!fuse_gate_with_baseline(
            &[("ZM_REG", 0x0002_100C, Some(1), false)],
            &baseline
        ).is_empty());
    }

    #[test]
    fn walk_rejects_indirect_sub_and_truncated_bit() {
        let mut rom = vec![0x71u8; 0x10];
        rom.extend([0x6B, 0x00]);
        rom.push(0x71);
        assert!(walk(&rom, 0x10, 1).is_err());
        // BIT header near the end of a short rom must not panic
        let mut short = vec![0u8; 0x208];
        short[0x200..0x206].copy_from_slice(&[0xFF, 0xB8, b'B', b'I', b'T', 0]);
        assert!(bit_tokens(&short).is_empty());
    }

    #[test]
    fn generic_payload_reproduces_fixed_builders() {
        let shadows = [1u32, 1, 4, 1, 1, 1, 1, 1];
        // Legacy payload: no compaction, one OPT_TPC write + eight shadows.
        let legacy = build_bip3_payload(&Bip3PayloadSpec {
            zero_sense: true,
            en_sw: true,
            writes: vec![(OPT_TPC_DISABLE, 0)],
            shadows: Some(shadows),
            compact: false,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(legacy, unlock_payload_bytes_with_opt(&shadows, 0));
        assert_eq!(legacy.len(), 123);

        let legacy_compact = build_bip3_payload(&Bip3PayloadSpec {
            zero_sense: true,
            en_sw: true,
            writes: vec![(OPT_TPC_DISABLE, 0)],
            shadows: Some(shadows),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(legacy_compact.len(), 109);
        assert!(legacy_compact.len() < legacy.len());

        // NVENC payload: two non-contiguous OPT writes; last four shadows compact.
        let nvenc = build_bip3_payload(&Bip3PayloadSpec {
            zero_sense: true,
            en_sw: true,
            writes: vec![(OPT_TPC_DISABLE, 0), (OPT_NVENC_DISABLE, 0)],
            shadows: Some(shadows),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(nvenc, unlock_payload_bytes_full(&shadows, 0, Some(0)));
        assert_eq!(nvenc.len(), 118);

        // GP104 whole-GPC surface payload (142 B without NVENC / 151 B with).
        let gpc_writes = vec![
            (OPT_GPC_DISABLE, 0),
            (OPT_TPC_DISABLE, 0),
            (OPT_GPC_DISABLE_CP, 0),
            (OPT_TPC_DISABLE_CP, 0),
            (OPT_PES_DISABLE, 0),
            (OPT_PES_DISABLE_CP, 0),
        ];
        let w = GpcReleaseValues {
            opt_gpc_disable: 0,
            opt_tpc_disable: 0,
            opt_gpc_disable_cp: 0,
            opt_tpc_disable_cp: 0,
            opt_pes_disable: 0,
            opt_pes_disable_cp: 0,
            opt_nvenc_disable: None,
        };
        let gpc = build_bip3_payload(&Bip3PayloadSpec {
            zero_sense: true,
            en_sw: true,
            writes: gpc_writes.clone(),
            shadows: Some(shadows),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(gpc, unlock_payload_bytes_gpc_release(&shadows, &w));
        assert_eq!(gpc.len(), 142);
        let mut gpc_nv_writes = gpc_writes.clone();
        gpc_nv_writes.push((OPT_NVENC_DISABLE, 0));
        let gpc_nv = build_bip3_payload(&Bip3PayloadSpec {
            zero_sense: true,
            en_sw: true,
            writes: gpc_nv_writes,
            shadows: Some(shadows),
            ..Default::default()
        })
        .unwrap();
        let w_nv = GpcReleaseValues { opt_nvenc_disable: Some(0), ..w };
        assert_eq!(gpc_nv, unlock_payload_bytes_gpc_release(&shadows, &w_nv));
        assert_eq!(gpc_nv.len(), 151);

        // PR #674 two-pass: stage 1 (GP104 109 B / GP100 100 B) and stage 2 (60 B).
        let stage1 = build_bip3_payload(&Bip3PayloadSpec {
            zero_sense: true,
            en_sw: true,
            writes: vec![(OPT_NVENC_DISABLE, 0)],
            shadows: Some(shadows),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(stage1, unlock_payload_bytes_two_pass_stage1(&shadows, 0, false));
        let stage1_gp100 = build_bip3_payload(&Bip3PayloadSpec {
            zero_sense: true,
            en_sw: true,
            writes: vec![(OPT_NVENC_DISABLE, 0)],
            shadows: Some(shadows),
            skip_shadow_addrs: vec![UNLOCK_SHADOWS[0]],
            ..Default::default()
        })
        .unwrap();
        assert_eq!(
            stage1_gp100,
            unlock_payload_bytes_two_pass_stage1(&shadows, 0, true)
        );
        let mut stage2_writes = gpc_writes.clone();
        stage2_writes.push((OPT_NVENC_DISABLE, 0));
        let stage2 = build_bip3_payload(&Bip3PayloadSpec {
            en_sw: true,
            writes: stage2_writes,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(
            stage2,
            unlock_payload_bytes_two_pass_stage2(0, Some(&w_nv), Some(0))
        );
        assert_eq!(stage2.len(), 60);
    }

    #[test]
    fn generic_payload_arbitrary_writes_and_sequence_limit() {
        // 300 contiguous writes: two 0x58 sequences (255 + 45, count is u8).
        let writes: Vec<(u32, u32)> = (0..300u32)
            .map(|i| (0x0010_0000 + 4 * i, 0xA000_0000 + i))
            .collect();
        let p = build_bip3_payload(&Bip3PayloadSpec {
            writes: writes.clone(),
            ..Default::default()
        })
        .unwrap();
        let mut off = 0usize;
        let mut got = Vec::new();
        let mut ops = Vec::new();
        while off < p.len() {
            let st = decode_step(&p, off, 1).unwrap();
            ops.push((st.op, st.values.len()));
            if st.op == 0x58 {
                for (i, v) in st.values.iter().enumerate() {
                    got.push((st.reg.unwrap() + 4 * i as u32, *v));
                }
            } else if st.op == 0x7A {
                got.push((st.reg.unwrap(), st.data.unwrap()));
            } else {
                panic!("unexpected opcode {:#x}", st.op);
            }
            off += st.size;
        }
        assert_eq!(off, p.len());
        assert_eq!(ops, vec![(0x58, 255), (0x58, 45)]);
        assert_eq!(got, writes);

        // --seq-max caps each sequence instruction (useful for small ROM slots).
        let p = build_bip3_payload(&Bip3PayloadSpec {
            writes: (0..6u32).map(|i| (0x0010_0000 + 4 * i, i)).collect(),
            max_seq_values: 3,
            ..Default::default()
        })
        .unwrap();
        let mut off = 0usize;
        let mut ops = Vec::new();
        while off < p.len() {
            let st = decode_step(&p, off, 1).unwrap();
            ops.push((st.op, st.values.len(), st.size));
            off += st.size;
        }
        assert_eq!(ops, vec![(0x58, 3, 18), (0x58, 3, 18)]);
        assert!(build_bip3_payload(&Bip3PayloadSpec {
            writes: vec![(0x10, 0)],
            max_seq_values: 1,
            ..Default::default()
        })
        .is_err());

        // Non-contiguous writes preserve caller order as ZM_REG instructions.
        let p = build_bip3_payload(&Bip3PayloadSpec {
            writes: vec![(0x0010_0000, 1), (0x0000_0010, 2), (0x0010_0004, 3)],
            ..Default::default()
        })
        .unwrap();
        let mut off = 0usize;
        let mut got = Vec::new();
        while off < p.len() {
            let st = decode_step(&p, off, 1).unwrap();
            assert_eq!(st.op, 0x7A);
            got.push((st.reg.unwrap(), st.data.unwrap()));
            off += st.size;
        }
        assert_eq!(
            got,
            vec![(0x0010_0000, 1), (0x0000_0010, 2), (0x0010_0004, 3)]
        );

        // Arbitrary offsets outside the known unlock allowlist are accepted
        // (research payload generation); OTP programming paths stay refused.
        let p = build_bip3_payload(&Bip3PayloadSpec {
            writes: vec![
                (0x0098_0000, 0xDEAD_BEEF),
                (0x0002_1500, 1), // NV_FUSE block, not on the unlock allowlist
                (0x8000_1000, 2), // display-head flag, not NV_FUSE core
            ],
            ..Default::default()
        })
        .unwrap();
        assert_eq!(p.len(), 27);
    }

    #[test]
    fn generic_payload_refuses_otp_and_shadow_collisions() {
        for bad in [
            (FUSECTRL, 0x0400_0002),
            (FUSECTRL, 0x0400_0001),
            (0x0002_1004, 0), // FUSEADDR
            (0x0002_100C, 1), // FUSEWDATA
            (0x0002_1010, 1), // FUSETIME_RD1
            (0x0002_1018, 1), // FUSETIME_PGM1
            (0x8002_1000, 0x0400_0002),
        ] {
            let err = build_bip3_payload(&Bip3PayloadSpec {
                writes: vec![bad],
                ..Default::default()
            })
            .unwrap_err();
            assert!(!err.0.is_empty());
        }
        // Valid FUSECTRL literals still pass.
        for good in FUSECTRL_VALUES {
            assert!(build_bip3_payload(&Bip3PayloadSpec {
                writes: vec![(FUSECTRL, good)],
                ..Default::default()
            })
            .is_ok());
        }
        let shadows = [1u32; 8];
        // Writing a shadow manually while --shadows restore is active must be
        // resolved explicitly with skip_shadow (no silent last-write surprise).
        let err = build_bip3_payload(&Bip3PayloadSpec {
            writes: vec![(UNLOCK_SHADOWS[2], 0)],
            shadows: Some(shadows),
            ..Default::default()
        })
        .unwrap_err();
        assert!(err.0.contains("--skip-shadow"));
        let p = build_bip3_payload(&Bip3PayloadSpec {
            writes: vec![(UNLOCK_SHADOWS[2], 0)],
            shadows: Some(shadows),
            skip_shadow_addrs: vec![UNLOCK_SHADOWS[2]],
            ..Default::default()
        })
        .unwrap();
        let mut rom = vec![0x71u8; 0x10];
        rom.extend_from_slice(&p);
        rom.push(0x71);
        let rep = walk(&rom, 0x10, 1).unwrap();
        assert!(rep
            .writes
            .iter()
            .any(|(_, a, v, _)| *a == UNLOCK_SHADOWS[2] && *v == Some(0)));
    }

    fn synth_padding_rom() -> Vec<u8> {
        // BIT 'I' token at 0x200, script table 0x310 -> script at 0x10
        // (one ZM_REG + DONE). Two provably-free 0x71 runs: 100 B + 31 B.
        let mut rom = vec![0u8; 0x400];
        rom[0x10..0x19].copy_from_slice(&zm_bytes(0x0010_0C00, 1));
        rom[0x19] = 0x71;
        for b in &mut rom[0x20..0x84] {
            *b = 0x71;
        }
        for b in &mut rom[0x90..0xAF] {
            *b = 0x71;
        }
        rom[0x200..0x206].copy_from_slice(&[0xFF, 0xB8, b'B', b'I', b'T', 0]);
        rom[0x208] = 12;
        rom[0x209] = 6;
        rom[0x20A] = 1;
        rom[0x20C] = b'I';
        rom[0x20D] = 1;
        rom[0x20E..0x210].copy_from_slice(&0x1Cu16.to_le_bytes());
        rom[0x210..0x212].copy_from_slice(&0x300u16.to_le_bytes());
        let sum: u8 = rom[0x200..0x20B].iter().fold(0u8, |a, &b| a.wrapping_add(b));
        rom[0x20B] = 0u8.wrapping_sub(sum);
        rom[0x300..0x302].copy_from_slice(&0x310u16.to_le_bytes());
        rom[0x310..0x312].copy_from_slice(&0x10u16.to_le_bytes());
        rom
    }

    #[test]
    fn fit_payload_in_rom_matches_patcher_capacity() {
        let rom = synth_padding_rom();
        let shadows = [1u32, 1, 4, 1, 1, 1, 1, 1];
        let p2 = unlock_payload_bytes_two_pass_stage2(
            0,
            Some(&GpcReleaseValues {
                opt_gpc_disable: 0,
                opt_tpc_disable: 0,
                opt_gpc_disable_cp: 0,
                opt_tpc_disable_cp: 0,
                opt_pes_disable: 0,
                opt_pes_disable_cp: 0,
                opt_nvenc_disable: Some(0),
            }),
            Some(0),
        );
        assert_eq!(p2.len(), 60);
        let fit = fit_payload_in_rom(&rom, None, 1, &p2).unwrap();
        assert_eq!(fit.entry, 0x10);
        assert_eq!(fit.runs, vec![(0x20, 0x84), (0x90, 0xAF)]);
        assert_eq!(fit.free_bytes, 100 + 31);
        assert_eq!(fit.usable_bytes(), 123);
        assert_eq!(fit.chunks(), 1);
        assert_eq!(fit.placements, vec![(0x20, 0, 60)]);

        // 109 B stage 1 fits as 87 B in run 1 + 22 B in run 2.
        let p1 = build_bip3_payload(&Bip3PayloadSpec {
            zero_sense: true,
            en_sw: true,
            writes: vec![(OPT_NVENC_DISABLE, 0)],
            shadows: Some(shadows),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(p1.len(), 109);
        let fit = fit_payload_in_rom(&rom, Some(0x10), 1, &p1).unwrap();
        assert_eq!(fit.chunks(), 2);
        assert_eq!(fit.placements, vec![(0x20, 0, 87), (0x90, 87, 22)]);

        // 14 ZM_REG writes = 126 B > 123 usable bytes must be refused.
        let too_big = build_bip3_payload(&Bip3PayloadSpec {
            writes: (0..14u32).map(|i| (0x0010_0000 + 4 * i, i)).collect(),
            ..Default::default()
        });
        // (14 contiguous writes compact to one 62 B sequence, so use the
        // uncompacted form to exceed the capacity.)
        assert!(too_big.is_ok());
        let oversized = build_bip3_payload(&Bip3PayloadSpec {
            compact: false,
            writes: (0..14u32).map(|i| (0x0010_0000 + 4 * i, i)).collect(),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(oversized.len(), 126);
        let err = fit_payload_in_rom(&rom, None, 1, &oversized).unwrap_err();
        assert!(err.0.contains("not enough free padding"));
    }
}
