//! M1 read-only cold-state sampler: BAR0 register table + badf bucketing +
//! PROM identity CRC. Pure reads; the only writes anywhere are log lines.
//!
//! Register table from task brief §3.2 (community cross-verified values;
//! PMC_BOOT_0 independently confirmed against open-gpu-kernel-modules
//! swref dev_pmc.h = 0x00000000).

use alloc::vec;
use log::info;
use uefi::boot::{self, OpenProtocolAttributes, OpenProtocolParams};
use uefi::Status;

use crate::pci::{FoundGpu, PciIo};

const BAR0: u8 = 0;

struct Reg(&'static str, u32);

/// Cross-family cold-state table (task brief §3.2).
const TABLE: &[Reg] = &[
    Reg("PMC_BOOT_0 chip-id", 0x0000_0000),
    Reg("FB_SIZE_MIB 0x1183a4", 0x0011_83a4),
    Reg("VGA_WORKSPACE 0x625f04", 0x0062_5f04),
    Reg("GFW_PLM 0x118128", 0x0011_8128),
    Reg("GFW_SCRATCH 0x118234", 0x0011_8234),
    Reg("GSP_CPUCTL 0x110100", 0x0011_0100),
    Reg("PGC6_BSI_SCRATCH15 0x1180fc", 0x0011_80fc),
    Reg("MMU_PLM 0x1fa7c8", 0x001f_a7c8),
    Reg("MMU_LOCK_LO 0x1fa82c", 0x001f_a82c),
    Reg("MMU_LOCK_HI 0x1fa830", 0x001f_a830),
    Reg("WPR2_LO 0x1fa824", 0x001f_a824),
    Reg("WPR2_HI 0x1fa828", 0x001f_a828),
    Reg("SEC2_CPUCTL 0x840100", 0x0084_0100),
    Reg("FUSE_OPT_FEAT_OVR_DISABLE 0x8203f0", 0x0082_03f0),
    Reg("FUSE_VER 0x824140", 0x0082_4140),
    Reg("FUSE_VER_DECODE 0x8241c0", 0x0082_41c0),
    // Blackwell (GB20x) fuse/selector surface (issue #168). On GB20x the
    // 0x823xxx sweep below IS the FEAT bank (the TU10x rows are the wrong
    // block there); the fuse words are the product-segmentation source -
    // GB206/GB202/GB203M all read FMLA32/IMLA1/2/4 = 3 and a byte-identical
    // readout word, with host writes dropped by a PL3-only PLM. 50-series
    // never reaches the transaction (asset_family has no 0x2bxx), so this
    // pre-driver SAMPLE is the only EFI-side window there is
    // (docs/blackwell-gb20x-status.md).
    Reg("FUSE_EN_SW_OVERRIDE 0x820040", 0x0082_0040),
    Reg("FUSE_SS_PLM 0x8200fc", 0x0082_00fc),
    Reg("SECURE_FEAT_OVR_QUADRO_WR 0x82038c", 0x0082_038c),
    Reg("FUSE_SS_DP 0x820224", 0x0082_0224),
    Reg("FUSE_SS_FFMA 0x82059c", 0x0082_059c),
    Reg("FUSE_SS_FMLA16 0x8207d4", 0x0082_07d4),
    Reg("FUSE_SS_FMLA32 0x8207d8", 0x0082_07d8),
    Reg("FUSE_SS_IMLA0 0x8207dc", 0x0082_07dc),
    Reg("FUSE_SS_IMLA1 0x8207e0", 0x0082_07e0),
    Reg("FUSE_SS_IMLA2 0x8207e4", 0x0082_07e4),
    Reg("FUSE_SS_IMLA3 0x8207e8", 0x0082_07e8),
    Reg("FUSE_SS_IMLA4 0x8207ec", 0x0082_07ec),
    Reg("FEAT_OVR_ECC 0x82380c", 0x0082_380c),
    Reg("FEAT_OVR_ECC_1 0x823810", 0x0082_3810),
    Reg("FEAT_READOUT_0 0x823814", 0x0082_3814),
    Reg("SM_ISSUE_RATE_MODIFIER 0x504204", 0x0050_4204),
    // AD10x-specific (64G BAR1 craft). On TU106 these are expected to
    // bucket as badf; that is itself a data point, not an error.
    Reg("AD1xx CYA 0x88724", 0x0008_8724),
    Reg("AD1xx CFG 0x88dcc", 0x0008_8dcc),
    Reg("AD1xx XVE_PLM 0x88ff4", 0x0008_8ff4),
    Reg("AD1xx BAR1_CAP_MIRROR 0x88bbc", 0x0008_8bbc),
    // Ada four-write chain targets (gpu-unlock-ada); cold values on AD107M
    // are an open measurement (next real-machine run answers them).
    Reg("ADA WPR_PLM 0x1fa7c4", 0x001f_a7c4),
    Reg("ADA WPRCFG_PLM 0x1fa7cc", 0x001f_a7cc),
    Reg("ADA FBPA_PLM 0x9a0148", 0x009a_0148),
    // The REAL Turing FEAT block (cmp50hx lines 294-296; the 0x823xxx sweep
    // measures a different locked block on Turing).
    Reg("TU10x FEAT_PLM 0x409650", 0x0040_9650),
    Reg("TU10x FEAT_SS0 0x409664", 0x0040_9664),
    // Readout of the same block (nlzy turing-unlock, same constant ssdiag
    // carries). Cold-state read doubles as the #10 factory-clamp probe once
    // a payload run opens the gate.
    Reg("TU10x FEAT_READOUT 0x409668", 0x0040_9668),
    // XP3G privilege domain + XVE config mirror + gated link-policy set
    // (inventory: cmp90hx-unlock 76940ae GEN3ADV rounds; ssdiag has carried
    // the same union Windows-side since field round 3 - this EFI-side cold
    // read is the pre-driver half of the answer). Open question #12: TU106
    // reads XP3G_PLM0 OPEN (cmp-features round) - what is still unknown is
    // whether the policy set behind the gate is live pre-driver or dead
    // (GA102 shape: host writes rejected even after FEAT/SEC2-ROP opens).
    // Readback here also seeds the relock-variance comparison: cold PLM
    // vs the driver's post-init value vs the post-handoff relock value.
    Reg("XP3G PLM0 0x8e1b0", 0x0008_e1b0),
    Reg("XP3G PLMC 0x8e1bc", 0x0008_e1bc),
    Reg("XP3G OVR0 0x8e110", 0x0008_e110),
    Reg("XP3G VAL0 0x8e120", 0x0008_e120),
    Reg("XVE LNKCAP 0x88084", 0x0008_8084),
    Reg("XVE LNKCTL 0x88088", 0x0008_8088),
    Reg("XVE LNKCAP2 0x880a4", 0x0008_80a4),
    Reg("XVE LNKCTL2 0x880a8", 0x0008_80a8),
    Reg("LNK MISC_1 0x8841c", 0x0008_841c),
    Reg("LNK VSEC_HIER 0x88610", 0x0008_8610),
    Reg("LNK LTSSM_KICK 0x8872c", 0x0008_872c),
    Reg("LNK LINK_CONFIG_0 0x8c040", 0x0008_c040),
    Reg("LNK PL_LINK_RATE 0x8c1c0", 0x0008_c1c0),
    Reg("LNK CYA_DISG2 0x8c2c0", 0x0008_c2c0),
];

/// FEAT override cluster, dword sweep (task brief: 0x823804-0x823820 focus;
/// cmp170hx: locked PL0 sees live dwords 0x823800-0x82382C + 0x823B00).
/// On Ampere/Ada/Blackwell this range is the real FEAT bank; only Turing's
/// lives at 0x4096xx. On Blackwell the stock words are readable and nonzero
/// (READOUT_1 is a fuse mirror - its fields are NOT the Ada rate law).
const FEAT_CLUSTER: core::ops::Range<u32> = 0x0082_3800..0x0082_3830;
const FEAT_ROW_REMAPPER_PLM: u32 = 0x0082_3b00;

const PROM_WINDOW: u64 = 0x0030_0000; // NV_PROM (VBIOS image) inside BAR0
const PROM_CRC_DWORDS: usize = 0x4000; // 64 KiB identity pass

/// badf poison bucketing (task brief §3.3): all-badf is NOT one bucket.
/// Unknown high-half badf codes (e.g. the 0xbadf5620 first measured on
/// AD107 SEC2_CPUCTL) fall into BADF_VARIANT instead of masquerading as ok.
fn classify(v: u32) -> &'static str {
    if v == !0u32 {
        "NO_DECODE"
    } else if v == 0xBADF_5040 {
        "PRIV_VIOLATION"
    } else if v == 0xBADF_1100 {
        "UNDECODED"
    } else if v & 0xFFFF_FF00 == 0xBADF_2000 {
        "FLOORSWEPT"
    } else if v >> 16 == 0xBADF {
        "BADF_VARIANT"
    } else {
        "ok"
    }
}

pub fn run(gpu: &FoundGpu) {
    info!("PHASE: SAMPLE (M1 read-only cold state)");
    info!(
        "SAMPLE: GPU 10de:{:04x} @ {:04x}:{:02x}:{:02x}.{}",
        gpu.device_id, gpu.seg, gpu.bus, gpu.dev, gpu.fun
    );
    let raw = if gpu.handle.is_none() {
        match crate::raw_pci::RawPci::open(gpu.seg, gpu.bus, gpu.dev, gpu.fun) {
            Ok(r) => {
                info!("SAMPLE: using RAW PciRootBridgeIo backend (target has no PciIo handle)");
                Some(r)
            }
            Err(e) => {
                info!("SAMPLE: raw PciRootBridgeIo backend open failed: {e}");
                return;
            }
        }
    } else {
        None
    };
    let proto = if let Some(handle) = gpu.handle {
        let proto = unsafe {
            boot::open_protocol::<PciIo>(
                OpenProtocolParams {
                    handle,
                    agent: boot::image_handle(),
                    controller: None,
                },
                OpenProtocolAttributes::GetProtocol,
            )
        };
        match proto {
            Ok(p) => Some(p),
            Err(e) => {
                info!("SAMPLE: open PciIo failed: {:?}", e.status());
                return;
            }
        }
    } else {
        None
    };
    let pci = match (&raw, &proto) {
        (Some(r), _) => r.as_pci(),
        (_, Some(p)) => &**p,
        _ => return,
    };

    // Opt-in identity enrollment surface: when \tx-prom-sha256.txt exists,
    // logs the SHA-256 of the fixed 1 MiB PROM window so an operator can
    // pin it for identity::authorize's (opt-in) tx-build gate. Gated on the
    // file's presence: an unconditional measurement would cost two full
    // 1 MiB PROM traversals per card on EVERY default boot (issue #38 speed
    // track). Never enrolls or authorizes anything by itself, and is a no-op
    // log line if BAR0 memory decode happens to be off here.
    if !crate::identity::measure_if_enrolled(&pci) {
        info!("IDENTITY: PROM not measured (\\tx-prom-sha256.txt absent, or the window was unreadable) - default boots pay zero PROM-read cost");
    }

    for Reg(name, off) in TABLE {
        let v = pci.bar_read_u32(BAR0, *off as u64);
        info!("SAMPLE {name} = {v:#010x} [{}]", classify(v));
    }

    // FEAT cluster sweep: the TU106-existence open question answers here.
    // Dword-stride only: u32 reads at non-4-aligned offsets are rejected by
    // the device (first measured on AD107: 36 misaligned reads -> UNSUPPORTED).
    let mut ok = 0usize;
    let mut badf = 0usize;
    let mut no_decode = 0usize;
    let mut errors = 0usize;
    let mut non_badf_values: alloc::vec::Vec<(u32, u32)> = alloc::vec::Vec::new();
    let mut sweep_offsets: alloc::vec::Vec<u32> =
        (FEAT_CLUSTER.clone().step_by(4)).collect();
    sweep_offsets.push(FEAT_ROW_REMAPPER_PLM);
    for off in sweep_offsets {
        match pci.bar_try_read_u32(BAR0, off as u64) {
            Some(v) => match classify(v) {
                "ok" => {
                    ok += 1;
                    non_badf_values.push((off, v));
                }
                "NO_DECODE" => no_decode += 1,
                _ => badf += 1,
            },
            None => errors += 1,
        }
    }
    let v = pci.bar_read_u32(BAR0, FEAT_ROW_REMAPPER_PLM as u64);
    let _ = v; // 0x823b00 already swept above; headline read kept for the log line below
    info!(
        "SAMPLE FEAT sweep 0x{:06x}-0x{:06x}+0x{:06x} (dword stride): {} ok / {} badf / {} all-ones / {} read-errors",
        FEAT_CLUSTER.start,
        FEAT_CLUSTER.end - 1,
        FEAT_ROW_REMAPPER_PLM,
        ok,
        badf,
        no_decode,
        errors
    );
    for (off, v) in non_badf_values {
        info!("SAMPLE FEAT 0x{off:06x} = {v:#010x} [ok]");
    }
    if ok == 0 && no_decode > 0 {
        // 0xffffffff means the BAR0 window is not decoding at all (MEM off at
        // handoff, or the dGPU is powered off). The claim enables MEM later;
        // an all-ones card that never changes is D3cold (iGPU-only boot).
        info!("SAMPLE: BAR0 not decoding at sample time (all-ones) - MEM enable happens in the claim; a card that stays all-ones after it is powered off (D3cold)");
    } else if ok == 0 {
        info!("SAMPLE FEAT cluster: NOT readable at PL0 on this chip (all badf) - recorded as the answer");
    }
    // FEAT_READOUT_1 headline: 0 = full speed, non-zero = fused selectors
    // present. The decode is a fuse mirror, not a rate: on Blackwell nonzero
    // is stock and selector 3 is ~half rate, not the Ada 1/8.
    let readout = pci.bar_read_u32(BAR0, 0x0082_3818);
    info!("SAMPLE FEAT_READOUT_1 = {readout:#010x} (0 = all selectors full; nonzero = fuse mirror, see docs/blackwell-gb20x-status.md)");

    // PSTRAPS (envytools hw/io/pstraps.html; NvStrapsReBar SetupNvStraps.c).
    // G80+: BAR1 size = SET0[15:14] + SET1[22:20] summed (0=64MiB, each +1
    // doubles, 10=64GiB); SET1[19:17]=BAR0 size index (16MiB<<idx);
    // SET1[23]=BAR3 size (0=2*BAR0, 1=1*BAR0); bit31=override-enable (0
    // restores ROM straps on reset). Turing ReBAR is real and works through
    // exactly these straps (NvStrapsReBar, verified GTX 16xx / RTX 20xx) -
    // the factory value is the read-only half of the TU106 BAR1 question.
    const BAR1_SIZES: [&str; 11] = [
        "64MiB", "128MiB", "256MiB", "512MiB", "1GiB", "2GiB", "4GiB", "8GiB", "16GiB", "32GiB",
        "64GiB",
    ];
    let straps0 = pci.bar_read_u32(BAR0, 0x0010_1000);
    let straps1 = pci.bar_read_u32(BAR0, 0x0010_100c);
    info!(
        "SAMPLE PSTRAPS SET0 0x101000 = {straps0:#010x} [{}] / SET1 0x10100c = {straps1:#010x} [{}]",
        classify(straps0),
        classify(straps1),
    );
    if classify(straps0) == "ok" && classify(straps1) == "ok" {
        let bar1_idx = ((straps0 >> 14) & 0x3) + ((straps1 >> 20) & 0x7);
        let bar0_idx = (straps1 >> 17) & 0x7;
        info!(
            "SAMPLE PSTRAPS decode: BAR1 index {bar1_idx} = {}  BAR0 index {bar0_idx} (16MiB<<idx)  BAR3={}BAR0  override_en={} (0 = ROM straps win on reset)",
            BAR1_SIZES.get(bar1_idx as usize).copied().unwrap_or("reserved(>10)"),
            if straps1 & 0x0080_0000 != 0 { "1x" } else { "2x" },
            straps0 >> 31,
        );
    }

    // PROM identity: CRC32 of the first 64 KiB of the VBIOS image window.
    let mut buf = vec![0u32; PROM_CRC_DWORDS];
    match pci.bar_read_u32_buf(BAR0, PROM_WINDOW, &mut buf) {
        Status::SUCCESS => {
            let bytes = unsafe {
                core::slice::from_raw_parts(buf.as_ptr() as *const u8, buf.len() * 4)
            };
            match boot::calculate_crc32(bytes) {
                Ok(crc) => {
                    let non_ff = buf.iter().filter(|&&w| w != !0u32).count();
                    let note = if buf[0] == !0u32 && non_ff == 0 {
                        " (window all-ones - CRC not an identity)"
                    } else if non_ff <= 4 {
                        // Blackwell (GB205 field-measured: PROM+0x0 = 0xffffc04c followed by
                        // ~207 KiB of 0xFF padding before the first PCI ROM image at 0x35400).
                        // Hashing only the first 64 KiB covers leading padding, not the VBIOS.
                        " (mostly 0xFF leading padding - first 64 KiB CRC not a VBIOS identity)"
                    } else {
                        ""
                    };
                    info!(
                        "SAMPLE NV_PROM first {:#x} bytes: crc32 {crc:#010x}, magic {:#010x}{note}",
                        buf.len() * 4,
                        buf[0],
                    );
                }
                Err(e) => info!("SAMPLE NV_PROM crc failed: {:?}", e.status()),
            }
        }
        st => info!("SAMPLE NV_PROM bulk read status {st:?}"),
    }

    info!("SAMPLE complete (read-only, nothing restored because nothing touched)");
}
