//! Read-only Ampere/Ada FEAT ECC / READOUT_3 / XVE capability diagnostics.
//!
//! Mirrors `tools/diag-unlock.py` `decode_feat_ecc()`, `decode_xve_caps()`,
//! `read_ampada_ecc_diag()` and `print_ampada_ecc_diag()`: every read is a
//! plain BAR0 read through the caller's `rd` closure; this module has no write
//! path. Unreadable (`0xbadfxxxx`) / all-ones fields degrade to raw values or
//! `UNREADABLE` instead of a false decode, matching the Python tool.

use super::{decode_plm, reg_readable};

const FEAT_PLM_0: u32 = 0x0082_3800;
const FEAT_OVR_ECC: u32 = 0x0082_380C;
const FEAT_OVR_ECC_1: u32 = 0x0082_3810;
const FEAT_READOUT_0: u32 = 0x0082_3814;
const FEAT_OVR_ROW_REMAP: u32 = 0x0082_3824;
const FEAT_OVR_ECC_2: u32 = 0x0082_382C;
const FEAT_OVR_30: u32 = 0x0082_3830;
const FEAT_READOUT_3: u32 = 0x0082_3834;
const FEAT_OVR_38: u32 = 0x0082_3838;
const FUSE_OPT_ECC_EN: u32 = 0x0082_0228;
const FUSE_OPT_FEAT_OVR_DIS: u32 = 0x0082_03F0;
const FBPA_CSTATUS: u32 = 0x009A_020C;
const FBHUB_TOP_0: u32 = 0x0010_0B18;
const FBHUB_TOP_1: u32 = 0x0010_0B24;
const LOCAL_MEMORY_RANGE: u32 = 0x0010_0CE0;
const LTC0_LTS0_ECC_STA: u32 = 0x0014_04F0;
const LTC0_LTS0_ECC_COR: u32 = 0x0014_04F4;
const LTC0_LTS0_ECC_UNC: u32 = 0x0014_04F8;
const LTC0_LTS0_INTR3: u32 = 0x0014_0588;
const XVE_CAP_VNDR: u32 = 0x0008_80B4;
const XVE_CAP_MSIX: u32 = 0x0008_80C8;
const XVE_PRIV_MISC_1: u32 = 0x0008_841C;
const XVE_RESET_CTRL: u32 = 0x0008_8700;
const XVE_CYA_71C: u32 = 0x0008_871C;
const XVE_CYA_724: u32 = 0x0008_8724;
const XVE_ECAP_REBAR: u32 = 0x0008_8BB0;
const XVE_REBAR_CAP: u32 = 0x0008_8BBC;
const XVE_REBAR_CTL: u32 = 0x0008_8BC0;
const XVE_SRIOV_VFS: u32 = 0x0008_8BD8;
const XVE_CFG_DCC: u32 = 0x0008_8DCC;
const XVE_ED0_PLM: u32 = 0x0008_8ED0;
const XVE_D0_PLM: u32 = 0x0008_8FE8;
const XVE_D4_PLM: u32 = 0x0008_8FEC;
const XVE_C_PLM: u32 = 0x0008_8FF8;

/// `FEAT_READOUT_0` bits 12..17: the six ECC block enable readouts.
const FEAT_ECC0_UNITS: [(u32, &str); 6] = [
    (12, "SM_LRF"),
    (13, "SM_L1_DATA"),
    (14, "SM_L1_TAG"),
    (15, "LTC"),
    (16, "DRAM"),
    (17, "SM_CBU"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatEccDecoded {
    pub dram: bool,
    pub ecc0_units: Vec<&'static str>,
    pub sram_bits: u32,
    pub r0_ecc_mask: u32,
    pub r2_ecc_mask: u32,
    pub r34_val: u32,
}

/// Decode `FEAT_READOUT_0` (0x823814), `READOUT_2` (0x823828) and
/// `READOUT_3` (0x823834), mirroring `decode_feat_ecc()` in diag-unlock.py.
pub fn decode_feat_ecc(r0: u32, r2: u32, r34: u32) -> FeatEccDecoded {
    let ecc_r0 = r0 & 0xFFFF_F000;
    let dram = (r0 >> 16) & 1 != 0;
    let ecc0_units: Vec<&'static str> = FEAT_ECC0_UNITS
        .iter()
        .filter(|&&(bit, _)| ((r0 >> bit) & 1) != 0)
        .map(|&(_, name)| name)
        .collect();
    let sram_r0_bits = (ecc_r0 & !(1u32 << 16)).count_ones();
    let r2_bits = (r2 & 0x0000_000E).count_ones();
    FeatEccDecoded {
        dram,
        ecc0_units,
        sram_bits: sram_r0_bits + r2_bits,
        r0_ecc_mask: ecc_r0,
        r2_ecc_mask: r2 & 0x0000_000E,
        r34_val: r34 & 0x7,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XveCaps {
    pub msix_cap_present: bool,
    pub msix_vectors: u32,
    pub msix_hidden: Option<bool>,
    pub msix_linked: bool,
    pub sriov_hidden: Option<bool>,
    pub sriov_linked: bool,
    pub sriov_total_vfs: u32,
    pub rebar_max_mb: u32,
    pub rebar_cur_mb: u32,
}

/// Read-only Ampere/Ada FEAT ECC, READOUT_3, FBPA/FBHUB/LTC0 and XVE
/// capability/PLM snapshot, mirroring `read_ampada_ecc_diag()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmpadaEccDiag {
    pub feat_plm_0: u32,
    pub opt_ecc_en: u32,
    pub opt_ovr_dis: u32,
    pub ecc0: u32,
    pub ecc1: u32,
    pub ecc2: u32,
    pub r0: u32,
    pub r2: u32,
    pub r34: u32,
    pub ovr30: u32,
    pub ovr38: u32,
    pub row_remap: u32,
    pub fbpa_cstatus: u32,
    pub fbhub_top_0: u32,
    pub fbhub_top_1: u32,
    pub local_mem_range: u32,
    pub ltc0_sta: u32,
    pub ltc0_cor: u32,
    pub ltc0_unc: u32,
    pub ltc0_intr3: u32,
    pub xve_c_plm: u32,
    pub xve_d0_plm: u32,
    pub xve_d4_plm: u32,
    pub xve_ed0_plm: u32,
    pub xve_reset_ctrl: u32,
    pub xve_cap_vndr: u32,
    pub xve_cap_msix: u32,
    pub xve_priv_misc_1: u32,
    pub xve_cya_71c: u32,
    pub xve_cya_724: u32,
    pub xve_ecap_rebar: u32,
    pub xve_rebar_cap: u32,
    pub xve_rebar_ctl: u32,
    pub xve_sriov_vfs: u32,
    pub xve_cfg_dcc: u32,
    pub decoded: Option<FeatEccDecoded>,
    pub xve_caps: XveCaps,
}

pub fn read_ampada_ecc_diag(rd: &dyn Fn(u32) -> u32) -> AmpadaEccDiag {
    let r0 = rd(FEAT_READOUT_0);
    let r2 = rd(0x0082_3828);
    let r34 = rd(FEAT_READOUT_3);
    let feat_plm_0 = rd(FEAT_PLM_0);
    let opt_ecc_en = rd(FUSE_OPT_ECC_EN);
    let opt_ovr_dis = rd(FUSE_OPT_FEAT_OVR_DIS);
    let ecc0 = rd(FEAT_OVR_ECC);
    let ecc1 = rd(FEAT_OVR_ECC_1);
    let ecc2 = rd(FEAT_OVR_ECC_2);
    let ovr30 = rd(FEAT_OVR_30);
    let ovr38 = rd(FEAT_OVR_38);
    let row_remap = rd(FEAT_OVR_ROW_REMAP);
    let fbpa_cstatus = rd(FBPA_CSTATUS);
    let fbhub_top_0 = rd(FBHUB_TOP_0);
    let fbhub_top_1 = rd(FBHUB_TOP_1);
    let local_mem_range = rd(LOCAL_MEMORY_RANGE);
    let ltc0_sta = rd(LTC0_LTS0_ECC_STA);
    let ltc0_cor = rd(LTC0_LTS0_ECC_COR);
    let ltc0_unc = rd(LTC0_LTS0_ECC_UNC);
    let ltc0_intr3 = rd(LTC0_LTS0_INTR3);
    let xve_c_plm = rd(XVE_C_PLM);
    let xve_d0_plm = rd(XVE_D0_PLM);
    let xve_d4_plm = rd(XVE_D4_PLM);
    let xve_ed0_plm = rd(XVE_ED0_PLM);
    let xve_reset_ctrl = rd(XVE_RESET_CTRL);
    let xve_cap_vndr = rd(XVE_CAP_VNDR);
    let xve_cap_msix = rd(XVE_CAP_MSIX);
    let xve_priv_misc_1 = rd(XVE_PRIV_MISC_1);
    let xve_cya_71c = rd(XVE_CYA_71C);
    let xve_cya_724 = rd(XVE_CYA_724);
    let xve_ecap_rebar = rd(XVE_ECAP_REBAR);
    let xve_rebar_cap = rd(XVE_REBAR_CAP);
    let xve_rebar_ctl = rd(XVE_REBAR_CTL);
    let xve_sriov_vfs = rd(XVE_SRIOV_VFS);
    let xve_cfg_dcc = rd(XVE_CFG_DCC);
    let decoded = if reg_readable(r0) && reg_readable(r2) {
        Some(decode_feat_ecc(r0, r2, r34))
    } else {
        None
    };
    let mut d = AmpadaEccDiag {
        feat_plm_0,
        opt_ecc_en,
        opt_ovr_dis,
        ecc0,
        ecc1,
        ecc2,
        r0,
        r2,
        r34,
        ovr30,
        ovr38,
        row_remap,
        fbpa_cstatus,
        fbhub_top_0,
        fbhub_top_1,
        local_mem_range,
        ltc0_sta,
        ltc0_cor,
        ltc0_unc,
        ltc0_intr3,
        xve_c_plm,
        xve_d0_plm,
        xve_d4_plm,
        xve_ed0_plm,
        xve_reset_ctrl,
        xve_cap_vndr,
        xve_cap_msix,
        xve_priv_misc_1,
        xve_cya_71c,
        xve_cya_724,
        xve_ecap_rebar,
        xve_rebar_cap,
        xve_rebar_ctl,
        xve_sriov_vfs,
        xve_cfg_dcc,
        decoded,
        xve_caps: XveCaps {
            msix_cap_present: false,
            msix_vectors: 0,
            msix_hidden: None,
            msix_linked: false,
            sriov_hidden: None,
            sriov_linked: false,
            sriov_total_vfs: 0,
            rebar_max_mb: 0,
            rebar_cur_mb: 0,
        },
    };
    d.xve_caps = decode_xve_caps(&d);
    d
}

/// Decode the GA102/Ampere/Ada XVE hidden capability bits
/// (MSI-X / SR-IOV / ReBAR), mirroring `decode_xve_caps()`.
pub fn decode_xve_caps(d: &AmpadaEccDiag) -> XveCaps {
    let cap_vndr = d.xve_cap_vndr;
    let cap_msix = d.xve_cap_msix;
    let priv_misc_1 = d.xve_priv_misc_1;
    let cya_71c = d.xve_cya_71c;
    let ecap_rebar = d.xve_ecap_rebar;
    let rebar_cap = d.xve_rebar_cap;
    let rebar_ctl = d.xve_rebar_ctl;
    let sriov_vfs = d.xve_sriov_vfs;

    let msix_present = reg_readable(cap_msix) && (cap_msix & 0xFF) == 0x11;
    let msix_vectors = if msix_present {
        ((cap_msix >> 16) & 0x7FF) + 1
    } else {
        0
    };
    let msix_hidden = if reg_readable(priv_misc_1) {
        Some(((priv_misc_1 >> 29) & 1) != 0)
    } else {
        None
    };
    let msix_linked = reg_readable(cap_vndr) && ((cap_vndr >> 8) & 0xFF) == 0xC8;

    let sriov_hidden = if reg_readable(cya_71c) {
        Some((cya_71c & 1) != 0)
    } else {
        None
    };
    let sriov_linked = reg_readable(ecap_rebar) && ((ecap_rebar >> 20) & 0xFFF) == 0xBCC;
    let sriov_total_vfs = if reg_readable(sriov_vfs) {
        (sriov_vfs >> 16) & 0xFFFF
    } else {
        0
    };

    let rebar_bits = if reg_readable(rebar_cap) {
        rebar_cap & 0x00FF_FFF0
    } else {
        0
    };
    let rebar_max_mb = if rebar_bits != 0 {
        let bit_len = 32 - rebar_bits.leading_zeros();
        if bit_len >= 5 {
            1u32 << (bit_len - 5)
        } else {
            0
        }
    } else {
        0
    };
    let rebar_cur_idx = if reg_readable(rebar_ctl) {
        Some((rebar_ctl >> 8) & 0x1F)
    } else {
        None
    };
    let rebar_cur_mb = match rebar_cur_idx {
        Some(idx) if idx <= 28 => 1u32 << idx,
        _ => 0,
    };

    XveCaps {
        msix_cap_present: msix_present,
        msix_vectors,
        msix_hidden,
        msix_linked,
        sriov_hidden,
        sriov_linked,
        sriov_total_vfs,
        rebar_max_mb,
        rebar_cur_mb,
    }
}

fn hex(v: u32) -> String {
    format!("0x{v:08x}")
}

/// Print-ready read-only ECC / READOUT_3 / XVE diagnostic block for
/// Ampere/Ada, matching `print_ampada_ecc_diag()` line-for-line.
pub fn ampada_ecc_diag_lines(rd: &dyn Fn(u32) -> u32, fam: &str) -> Vec<String> {
    let d = read_ampada_ecc_diag(rd);
    let mut lines = Vec::new();
    lines.push(format!(
        "  --- ampere/ada FEAT ECC / READOUT_3 / XVE ({fam}, read-only) ---"
    ));
    lines.push(format!(
        "  FEAT_PLM_0(0x823800)={} ({}) OPT_ECC_EN(0x820228)={} OPT_OVR_DIS(0x8203f0)={}",
        hex(d.feat_plm_0),
        decode_plm(d.feat_plm_0),
        hex(d.opt_ecc_en),
        hex(d.opt_ovr_dis)
    ));
    lines.push(format!(
        "  ECC0(0x82380c)={} ECC1(0x823810)={} ECC2(0x82382c)={} ROW_REMAP(0x823824)={}",
        hex(d.ecc0),
        hex(d.ecc1),
        hex(d.ecc2),
        hex(d.row_remap)
    ));
    lines.push(format!(
        "  READOUT_0(0x823814)={} READOUT_2(0x823828)={} READOUT_3(0x823834)={} OVR30/38={}/{}",
        hex(d.r0),
        hex(d.r2),
        hex(d.r34),
        hex(d.ovr30),
        hex(d.ovr38)
    ));
    if let Some(dec) = &d.decoded {
        let units = if dec.ecc0_units.is_empty() {
            "none".to_string()
        } else {
            dec.ecc0_units.join(",")
        };
        lines.push(format!(
            "  ECC decoded: DRAM={} SRAM_bits={} ecc0_units=[{}] R34={:#x}",
            if dec.dram { "ON" } else { "OFF" },
            dec.sram_bits,
            units,
            dec.r34_val
        ));
    }
    lines.push(format!(
        "  FBPA_CSTATUS(0x9a020c)={} FBHUB_TOP(0x100b18/24)={}/{} LMR(0x100ce0)={}",
        hex(d.fbpa_cstatus),
        hex(d.fbhub_top_0),
        hex(d.fbhub_top_1),
        hex(d.local_mem_range)
    ));
    lines.push(format!(
        "  LTC0_LTS0 ECC: STA={} COR={} UNC={} INTR3={}",
        hex(d.ltc0_sta),
        hex(d.ltc0_cor),
        hex(d.ltc0_unc),
        hex(d.ltc0_intr3)
    ));
    lines.push(format!(
        "  XVE_C_PLM(0x088ff8)={} ({}) XVE_RESET_CTRL(0x088700)={}",
        hex(d.xve_c_plm),
        decode_plm(d.xve_c_plm),
        hex(d.xve_reset_ctrl)
    ));
    lines.push(format!(
        "  XVE_PLMs: D0(0x088fe8)={} D4(0x088fec)={} ED0(0x088ed0)={}",
        hex(d.xve_d0_plm),
        hex(d.xve_d4_plm),
        hex(d.xve_ed0_plm)
    ));
    let xc = d.xve_caps;
    let msix_st = match xc.msix_hidden {
        None => "UNREADABLE",
        Some(true) => "HIDDEN",
        Some(false) => "VISIBLE",
    };
    let sriov_st = match xc.sriov_hidden {
        None => "UNREADABLE",
        Some(true) => "HIDDEN",
        Some(false) => "VISIBLE",
    };
    lines.push(format!(
        "  XVE MSI-X: PRIV_MISC_1(0x08841c)={} ({}) CAP_VNDR(0x0880b4)={} (linked={}) CAP_MSIX(0x0880c8)={} (vecs={})",
        hex(d.xve_priv_misc_1),
        msix_st,
        hex(d.xve_cap_vndr),
        if xc.msix_linked { "YES" } else { "NO" },
        hex(d.xve_cap_msix),
        xc.msix_vectors
    ));
    lines.push(format!(
        "  XVE SR-IOV/ReBAR: 71C(0x08871c)={} ({}, linked={}, totalVFs={}) 724={} DCC={} REBAR_CAP={} (max={}MiB) CTL={} (cur={}MiB)",
        hex(d.xve_cya_71c),
        sriov_st,
        if xc.sriov_linked { "YES" } else { "NO" },
        xc.sriov_total_vfs,
        hex(d.xve_cya_724),
        hex(d.xve_cfg_dcc),
        hex(d.xve_rebar_cap),
        xc.rebar_max_mb,
        hex(d.xve_rebar_ctl),
        xc.rebar_cur_mb
    ));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn ga102_regs() -> HashMap<u32, u32> {
        let mut regs = HashMap::new();
        for &(k, v) in &[
            (0x0000_0000u32, 0xB720_00A1u32),
            (0x0082_0228, 0),
            (0x0082_03F0, 0),
            (0x0082_3800, 0xFFFF_FFFF),
            (0x0082_3804, 0xFFFF_FFFF),
            (0x0082_3808, 0x0390_0888),
            (0x0082_380C, 0x0088_8888),
            (0x0082_3810, 0x002A_AAAA),
            (0x0082_3814, 0x0000_0300),
            (0x0082_3824, 0x0000_0001),
            (0x0082_3828, 0x0000_0000),
            (0x0082_382C, 0x0000_0008),
            (0x0082_3830, 0x0000_0003),
            (0x0082_3834, 0x0000_0000),
            (0x0082_3838, 0x0000_0000),
            (0x009A_020C, 0x0000_0800),
            (0x0010_0B18, 0x002E_FFFF),
            (0x0010_0B24, 0x002E_FFFF),
            (0x0010_0CE0, 0x0000_0308),
            (0x0014_04F0, 0x0000_0000),
            (0x0014_04F4, 0x0000_0000),
            (0x0014_04F8, 0x0000_0000),
            (0x0014_0588, 0x006F_0000),
            (0x0008_80B4, 0x0114_0009),
            (0x0008_80C8, 0x0005_0011),
            (0x0008_841C, 0x20B6_0500),
            (0x0008_8700, 0x0000_0FFE),
            (0x0008_871C, 0x00D0_0011),
            (0x0008_8724, 0x0000_0028),
            (0x0008_8BB0, 0xC1C1_0015),
            (0x0008_8BBC, 0x0007_FC00),
            (0x0008_8BC0, 0x0000_0E01),
            (0x0008_8BD8, 0x0010_0010),
            (0x0008_8DCC, 0x8000_0008),
            (0x0008_8ED0, 0xFFFF_FFCF),
            (0x0008_8FE8, 0xFFFF_FFCF),
            (0x0008_8FEC, 0xFFFF_FFCF),
            (0x0008_8FF8, 0xFFFF_FFFF),
        ] {
            regs.insert(k, v);
        }
        regs
    }

    #[test]
    fn decode_feat_ecc_stock_sram_full() {
        let st = decode_feat_ecc(0x0000_0300, 0x0000_0000, 0x0);
        assert!(!st.dram);
        assert_eq!(st.sram_bits, 0);
        assert!(st.ecc0_units.is_empty());
        assert_eq!(st.r34_val, 0);

        let sr = decode_feat_ecc(0xED8E_F300, 0x0000_000E, 0x7);
        assert!(!sr.dram);
        assert_eq!(sr.sram_bits, 17);
        assert_eq!(
            sr.ecc0_units,
            vec!["SM_LRF", "SM_L1_DATA", "SM_L1_TAG", "LTC", "SM_CBU"]
        );
        assert_eq!(sr.r34_val, 7);

        let fu = decode_feat_ecc(0xED8F_F300, 0x0000_000E, 0x0);
        assert!(fu.dram);
        assert_eq!(fu.sram_bits, 17);
        assert!(fu.ecc0_units.contains(&"DRAM"));
    }

    #[test]
    fn ampada_ecc_diag_lines_matches_diag_unlock_read_only() {
        let regs = ga102_regs();
        let rd = |off: u32| *regs.get(&off).unwrap_or(&0);
        let lines = ampada_ecc_diag_lines(&rd, "ampere").join("\n");
        assert!(lines.contains("FEAT_PLM_0(0x823800)=0xffffffff"));
        assert!(lines.contains("ECC0(0x82380c)=0x00888888 ECC1(0x823810)=0x002aaaaa ECC2(0x82382c)=0x00000008"));
        assert!(lines.contains("DRAM=OFF SRAM_bits=0 ecc0_units=[none] R34=0x0"));
        assert!(lines.contains("LMR(0x100ce0)=0x00000308"));
        assert!(lines.contains("LTC0_LTS0 ECC: STA=0x00000000"));
        assert!(lines.contains("XVE_C_PLM(0x088ff8)=0xffffffff"));
        assert!(lines.contains("XVE_PLMs: D0(0x088fe8)=0xffffffcf D4(0x088fec)=0xffffffcf ED0(0x088ed0)=0xffffffcf"));
        assert!(lines.contains("XVE MSI-X: PRIV_MISC_1(0x08841c)=0x20b60500 (HIDDEN) CAP_VNDR(0x0880b4)=0x01140009 (linked=NO) CAP_MSIX(0x0880c8)=0x00050011 (vecs=6)"));
        assert!(lines.contains("XVE SR-IOV/ReBAR: 71C(0x08871c)=0x00d00011 (HIDDEN, linked=NO, totalVFs=16)"));
        assert!(lines.contains("max=16384MiB"));
        assert!(lines.contains("cur=16384MiB"));
    }

    #[test]
    fn decode_xve_caps_stock_vs_unhidden_and_badf() {
        let mut regs = ga102_regs();
        let rd = |r: &HashMap<u32, u32>, off: u32| *r.get(&off).unwrap_or(&0);
        let st = read_ampada_ecc_diag(&|off| rd(&regs, off)).xve_caps;
        assert!(st.msix_cap_present);
        assert_eq!(st.msix_vectors, 6);
        assert!(st.msix_hidden.unwrap());
        assert!(!st.msix_linked);
        assert!(st.sriov_hidden.unwrap());
        assert!(!st.sriov_linked);
        assert_eq!(st.sriov_total_vfs, 16);
        assert_eq!(st.rebar_max_mb, 16384);
        assert_eq!(st.rebar_cur_mb, 16384);

        regs.insert(0x0008_841C, 0x00B6_0500);
        regs.insert(0x0008_80B4, 0x0114_C809);
        regs.insert(0x0008_871C, 0x00D0_0010);
        regs.insert(0x0008_8BB0, 0xBCC1_0015);
        regs.insert(0x0008_8BBC, 0x007F_FC00);
        regs.insert(0x0008_8BC0, 0x0000_0801);
        let un = read_ampada_ecc_diag(&|off| rd(&regs, off)).xve_caps;
        assert!(!un.msix_hidden.unwrap());
        assert!(un.msix_linked);
        assert!(!un.sriov_hidden.unwrap());
        assert!(un.sriov_linked);
        assert_eq!(un.rebar_max_mb, 262144);
        assert_eq!(un.rebar_cur_mb, 256);

        regs.insert(0x0008_841C, 0xBADF_5040);
        regs.insert(0x0008_871C, 0xBADF_5040);
        regs.insert(0x0008_80C8, 0xBADF_5040);
        regs.insert(0x0008_8BBC, 0xBADF_5040);
        let bd = read_ampada_ecc_diag(&|off| rd(&regs, off)).xve_caps;
        assert_eq!(bd.msix_hidden, None);
        assert_eq!(bd.sriov_hidden, None);
        assert!(!bd.msix_cap_present);
        assert_eq!(bd.msix_vectors, 0);
        assert_eq!(bd.rebar_max_mb, 0);
    }

    #[test]
    fn ampada_ecc_diag_fails_closed_on_all_ones_and_badf() {
        let rd = |_off: u32| 0xffff_ffffu32;
        let d = read_ampada_ecc_diag(&rd);
        assert!(d.decoded.is_none());
        assert_eq!(d.xve_caps.msix_hidden, None);
        assert_eq!(d.xve_caps.sriov_hidden, None);
        assert!(!d.xve_caps.msix_cap_present);
        assert_eq!(d.xve_caps.msix_vectors, 0);
        assert_eq!(d.xve_caps.rebar_max_mb, 0);
        assert!(!d.xve_caps.msix_linked);

        let rd = |_off: u32| 0xbadf_5040u32;
        let d = read_ampada_ecc_diag(&rd);
        assert!(d.decoded.is_none());
        assert_eq!(d.xve_caps.msix_hidden, None);
        assert_eq!(d.xve_caps.sriov_hidden, None);
        assert!(!d.xve_caps.msix_cap_present);
        assert_eq!(d.xve_caps.rebar_max_mb, 0);
    }
}
