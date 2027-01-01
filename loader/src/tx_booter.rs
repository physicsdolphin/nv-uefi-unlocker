//! Booter publication + execution + selectors + FLR — final transaction
//! segment, behavioral port of unlock_610.c (434-489, 749-800, 878-920,
//! 1113-1432) and prep_610.c (boot_desc parse, booter patch, wpr_meta_pack).


use log::info;

use crate::tx::{TxError, TxGpu};
use crate::tx_fwsec::LayoutOut;
use crate::tu11x_fuse_core as tf;

#[path = "btl1_signature.rs"]
mod btl1_signature;

pub const WPR_META_MAGIC: u64 = 0xdc3a_ae21_371a_60b3;
pub const WPR_META_SIZE: usize = 256;
pub const V67_SIZE: usize = 0xfa00;
pub const SS0_UNLOCK: u32 = 0x8888_8888;
pub const SS1_UNLOCK: u32 = 0x8;
/// `NV_FUSE_FEATURE_OVERRIDE_QUADRO` (0x00823808, behind `FEAT_PLM` 0x00823804;
/// ga102_dev_fuse.h): SMOOTHLINE/POLYMODE/TWOSIDED_LIGHT = QUADRO (0) with
/// OVERRIDE = TRUE (bits 3, 7, 11) + TFQ = ENABLED/OVERRIDE (bits 20, 23) +
/// SM_TTU = ENABLED/OVERRIDE (bits 24, 25).
#[cfg(feature = "tx")]
pub const QUADRO_UNLOCK: u32 = 0x0390_0888;
/// `NV_FUSE_FEATURE_READOUT` (0x00823814) Quadro fields mask:
/// SMOOTHLINE[1:0] | POLYMODE[3:2] | TWOSIDED_LIGHT[5:4] | TFQ[8] | SM_TTU[9].
/// Excludes ECC bits [31:12] so ECC-enabled GPUs are never false-rejected.
#[cfg(feature = "tx")]
pub const QUADRO_READOUT_MASK: u32 = 0x0000_033f;
/// Expected masked `NV_FUSE_FEATURE_READOUT` when `QUADRO_UNLOCK` takes effect:
/// all three graphics paths QUADRO (0) + TFQ=1 (bit 8) + SM_TTU=1 (bit 9).
#[cfg(feature = "tx")]
pub const QUADRO_READOUT_UNLOCK: u32 = 0x0000_0300;
pub const BTL1_MAGIC: u32 = 0x314C_5442;

fn le32(d: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([d[o], d[o + 1], d[o + 2], d[o + 3]])
}
fn wr64(d: &mut [u8], o: usize, v: u64) {
    d[o..o + 8].copy_from_slice(&v.to_le_bytes());
}
fn rd64(d: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(d[o..o + 8].try_into().unwrap())
}

/// GSP boot descriptor (prep_610.c gpu_unlock_boot_desc_parse, extended
/// with the Turing RM_RISCV_UCODE_DESC **v4** variant, 76 bytes).
pub struct BootDesc {
    pub code_offset: u32,
    pub data_offset: u32,
    pub manifest_offset: u32,
    pub image_size: u32,
}

#[cfg(feature = "tx")]
pub fn boot_desc_parse(desc: &[u8], image_size: u32) -> Result<BootDesc, TxError> {
    let f = |i: usize| le32(desc, i * 4);
    if desc.len() == 76 {
        // v4 "eb riscv boot": bootloader d1/d2 + param d3/d4 are the only
        // populated ranges on TU102; monitor/data/code (d8/d10/d12) are
        // zero and flow into WprMeta verbatim (kgspPopulateWprMeta_TU102).
        if f(0) != 4 {
            return Err(TxError::EInval);
        }
        for &i in &[1usize, 3] {
            let (off, len) = (f(i), f(i + 1));
            if len == 0 || off > image_size || len > image_size - off {
                return Err(TxError::ERange);
            }
        }
        return Ok(BootDesc {
            manifest_offset: f(8),
            data_offset: f(10),
            code_offset: f(12),
            image_size,
        });
    }
    if desc.len() != 84
        || f(0) != 5
        || f(14) != 1
        || f(19) != image_size
        || f(20) != 0
    {
        return Err(TxError::EInval);
    }
    for &i in &[1usize, 3, 8, 10, 12] {
        let (off, len) = (f(i), f(i + 1));
        if len == 0 || off > image_size || len > image_size - off {
            return Err(TxError::ERange);
        }
    }
    for i in 5..=7 {
        if f(i) != 0 {
            return Err(TxError::EIO); // secure-partition boot not supported
        }
    }
    for i in 15..=18 {
        if f(i) != 0 {
            return Err(TxError::EIO);
        }
    }
    Ok(BootDesc {
        manifest_offset: f(8),
        data_offset: f(10),
        code_offset: f(12),
        image_size,
    })
}

/// Booter bundle header (BTL1), field names follow the kernel's
/// s_allocateUcodeFromBinArchive header struct (kernel_gsp_booter.c).
pub struct BooterHdr {
    /// fields[0]/[1]: non-secure IMEM offset/size inside the image.
    pub imem_ns_off: u32,
    pub imem_ns_size: u32,
    /// fields[2]/[3]: DMEM offset/size inside the image.
    pub data_off: u32,
    pub data_size: u32,
    /// fields[5]/[6]: secure IMEM offset/size inside the image.
    pub app_code_off: u32,
    pub app_code_size: u32,
    pub patch_loc: u32,
    pub engine_id: u32,
    pub ucode_id: u32,
    pub num_sigs: u32,
    /// Per-signature size (sig_total / num_sigs): 384 (RSA) on GA10x/Ada,
    /// 16 on TU102 BOOT_DIRECT.
    pub sig_bytes: u32,
}

/// Load and validate a BTL1 booter bundle. Geometry comes from the bundle
/// header itself and is cross-checked against the per-family pins measured
/// from pinned 610.43.03 (constitution: identity pinned, no silent drift).
#[cfg(feature = "tx")]
pub fn load_booter<'a>(bundle: &'a [u8], family: &str) -> Result<(BooterHdr, &'a [u8], &'a [u8]), TxError> {
    if bundle.len() < 72 || le32(bundle, 0) != BTL1_MAGIC || le32(bundle, 4) != 1 {
        return Err(TxError::EInval);
    }
    let h = |i: usize| le32(bundle, 8 + i * 4);
    let image_size = le32(bundle, 8 + 14 * 4);
    let sig_total = le32(bundle, 8 + 15 * 4);
    // BTL1 field 13 stores the TOTAL signature bytes, like trailer field 15.
    // Downstream booter_patch_stock needs a SINGLE signature's byte length.
    let sig_bytes = match btl1_signature::per_signature_size(h(12), h(13), sig_total) {
        Some(bytes) => bytes,
        None => {
            info!("Booter: signature table inconsistent");
            return Err(TxError::EInval);
        }
    };
    let hdr = BooterHdr {
        imem_ns_off: h(0),
        imem_ns_size: h(1),
        data_off: h(2),
        data_size: h(3),
        app_code_off: h(5),
        app_code_size: h(6),
        patch_loc: h(9),
        ucode_id: h(10),
        engine_id: h(11),
        num_sigs: h(12),
        sig_bytes,
    };
    // The metadata helper validates numSigs, both totals, and divisibility.
    // Ensure the selected stock signature patch fits the image.
    if hdr.patch_loc as u64 + hdr.sig_bytes as u64 > image_size as u64
    {
        info!("Booter: signature table inconsistent");
        return Err(TxError::EInval);
    }
    // IMEM/DMEM transfer ranges inside the image, 256B Falcon blocks.
    let ranges = [
        (hdr.imem_ns_off, hdr.imem_ns_size),
        (hdr.data_off, hdr.data_size),
        (hdr.app_code_off, hdr.app_code_size),
    ];
    for (off, size) in ranges {
        if off as u64 + size as u64 > image_size as u64 || off % 256 != 0 || size % 256 != 0 {
            info!("Booter: transfer range outside image ({off:#x}+{size:#x})");
            return Err(TxError::EInval);
        }
    }
    // Per-family pins (measured 2026-10-25 from pinned 610.43.03 bundles):
    // image size, patch_loc, ucode_id, engine_id, num_sigs, per-sig bytes.
    // "scrub" = the kernel-exact SEC2 scrubber BINDATA (boot-type HS).
    let (img, patch, ucode, engine, nsigs, per_sig) = match family {
        "ga102" => (60416, 35344, 3, 1, 2, 384),
        "ad102" => (56832, 32272, 3, 1, 2, 384),
        // tu11x measured from the pinned TU116 bundle (2026-11-04, issue
        // #151): image 256B smaller than TU102's, patch slot 0x8600 (not
        // 0x8700), same engine/ucode/sig-table shape.
        "tu11x" => (58880, 34304, 0xd, 1, 1, 16),
        "tu10x" => (59136, 34560, 0xd, 1, 1, 16),
        "scrub" => (7424, 0x1a00, 0xd, 1, 2, 384),
        _ => {
            info!("Booter: unknown family {family}");
            return Err(TxError::EInval);
        }
    };
    if image_size != img
        || hdr.patch_loc != patch
        || hdr.ucode_id != ucode
        || hdr.engine_id != engine
        || hdr.num_sigs != nsigs
        || sig_total != per_sig * nsigs
        || bundle.len() != 72 + image_size as usize + sig_total as usize
    {
        info!(
            "Booter: geometry mismatch for {family} (image {image_size} patch {:#x} ucode {:#x} sigs {} total {sig_total})",
            hdr.patch_loc, hdr.ucode_id, hdr.num_sigs
        );
        return Err(TxError::EInval);
    }
    Ok((
        hdr,
        &bundle[72..72 + image_size as usize],
        &bundle[72 + image_size as usize..],
    ))
}

/// prep_610.c gpu_unlock_booter_patch: install the fuse-selected stock
/// signature into the patch slot (num_sigs-1-fuse_ver indexing).
///
/// The indexing, the bounds and the copy live in the dependency-free
/// btl1_signature module, so sim/tests runs this exact code on the host
/// (loader is an x86_64-unknown-uefi crate and never runs under `cargo test`).
#[cfg(feature = "tx")]
pub fn booter_patch_stock(image: &mut [u8], hdr: &BooterHdr, signatures: &[u8], fuse_ver: u32) -> Result<(), TxError> {
    // Turing BOOT_DIRECT bundles carry exactly ONE signature (SIG_PROD,
    // 16B AES): there is no fuse-version table to index, so index 0 is
    // pinned. Only the GA10x/Ada two-slot layout indexes by fuse version -
    // the blanket num_sigs<2 refusal this replaced rejected the whole Turing
    // bundle (fifth TU106 fire, 2026-10-27).
    btl1_signature::install_stock_signature(
        image,
        hdr.patch_loc,
        hdr.num_sigs,
        hdr.sig_bytes,
        fuse_ver,
        signatures,
    )
    .map_err(|err| match err {
        btl1_signature::SlotError::IndexOutOfRange => TxError::ERange,
        btl1_signature::SlotError::TableInconsistent => TxError::EInval,
    })
}

// booter_patch_v67 (patch-slot image overlay) was removed 2026-11-25: the
// live payload vehicle DMA's the V67 image as the SIGNATURE staging
// (tx.rs copies it into sig_dma; the unbounded signature copy is the
// exploit), so the image-slot variant had no callers.

/// Radix: three-level page tables over the GSP image, carved from ONE
/// contiguous DMA block (EFI-friendly variant of the per-page C allocator;
/// the tree only needs valid per-page device addresses).
pub struct RadixBlock {
    pub dma: crate::pci::DmaBuffer,
    pub level0: u64, // device address of L0
    pub pages: usize,
}

pub fn radix_build(gpu: &TxGpu, image: &[u8]) -> Result<RadixBlock, TxError> {
    const PAGE: usize = 4096;
    let leaves = image.len().div_ceil(PAGE);
    let l2 = leaves.div_ceil(512);
    let l1 = l2.div_ceil(512).max(1);
    let tables = 1 + l1 + l2;
    let total = tables + leaves;
    let dma = gpu.pci.dma_alloc(total * PAGE).map_err(|_| TxError::ENodev)?;
    // Safety: dma.host is valid for total*PAGE bytes.
    let mem = unsafe { core::slice::from_raw_parts_mut(dma.host, total * PAGE) };
    for b in mem.iter_mut() {
        *b = 0;
    }
    let dev = dma.dev;
    let page_addr = |i: usize| dev + (i as u64) * PAGE as u64;
    // leaves
    for i in 0..leaves {
        let off = i * PAGE;
        let n = (image.len() - off).min(PAGE);
        mem[tables * PAGE + off..tables * PAGE + off + n].copy_from_slice(&image[off..off + n]);
    }
    // tables
    let mut first = 0usize;
    for level in 0..3 {
        let counts = [1usize, l1, l2, leaves];
        let child = first + counts[level];
        for i in 0..counts[level] {
            let at = i * (PAGE / 8);
            let n = (counts[level + 1] - at).min(PAGE / 8);
            for e in 0..n {
                let addr = page_addr(child + at + e);
                let dst = (first + i) * PAGE + e * 8;
                wr64(mem, dst, addr);
            }
        }
        first = child;
    }
    if !crate::ultrafast() {
        info!("radix: leaves={leaves} tables={tables} level0={dev:#x}");
    }
    Ok(RadixBlock { dma, level0: dev, pages: total })
}

/// prep_610.c gpu_unlock_wpr_meta_pack, 1:1.
#[allow(clippy::too_many_arguments)]
#[cfg(feature = "tx")]
pub fn wpr_meta_pack(
    meta: &mut [u8],
    layout: &LayoutOut,
    family: &str,
    frts_size: u64,
    signature_dma: u64,
    signature_size: u64,
    radix_dma: u64,
    image_size: u64,
    boot_dma: u64,
    boot: &BootDesc,
) -> Result<(), TxError> {
    // FB size and VGA reservation come from the layout that produced the
    // offsets - they must not be re-read from the device here (the VGA
    // register is gated on a non-console dGPU and a strict re-read EIO'd).
    let fb_size = layout.fb_size;
    let vga_offset = layout.vga_base;
    if signature_size == 0 || image_size == 0 || boot.image_size == 0
        || vga_offset >= fb_size
        || radix_dma & 4095 != 0 || boot_dma & 4095 != 0
        || layout.frts_offset >= layout.wpr_end
        || frts_size != layout.wpr_end - layout.frts_offset
        || layout.wpr_end > vga_offset
        || image_size > layout.boot_offset - layout.gsp_offset
        || boot.image_size as u64 > layout.frts_offset - layout.boot_offset
    {
        return Err(TxError::EInval);
    }
    for b in meta.iter_mut() {
        *b = 0;
    }
    wr64(meta, 0, WPR_META_MAGIC);
    wr64(meta, 8, 1);
    wr64(meta, 16, radix_dma);
    wr64(meta, 24, image_size);
    wr64(meta, 32, boot_dma);
    wr64(meta, 40, boot.image_size as u64);
    wr64(meta, 48, boot.code_offset as u64);
    wr64(meta, 56, boot.data_offset as u64);
    wr64(meta, 64, boot.manifest_offset as u64);
    wr64(meta, 72, signature_dma);
    wr64(meta, 80, signature_size);
    // TU102 heap geometry is driver-EXACT (cmp50hx v2.63/v2.73, from the
    // live driver's own WPR meta dump on 40HX 8GB: gspFwHeap=0x1f7900000+
    // 0x6900000): the booter VALIDATES these fields and rejects the whole
    // meta on mismatch - cleanly, with no signature DMA and no visible
    // status on BOOT_DIRECT (eighth fire: payload silently no-op'd). The
    // size is the driver's per-FB constant and must NOT be recomputed from
    // the aligned offsets (v2.73: the driver keeps a 0xA0000 gap between
    // heap-end and gspFwOffset; recomputing inflated the heap and broke the
    // layout). With our gspFwOffset this formula reproduces the driver dump
    // bit-for-bit: heapOffset = 0x1f7900000.
    let (nonwpr_off, nonwpr_size, wpr_start, heap_off, heap_size, flags) = if crate::tx::family_is_turing(family) {
        const MB: u64 = 1024 * 1024;
        // small-WPR is the TURING default (attempt7/8, 2026-11-30): the
        // Cyridd 40HX recipe (960 KiB heap below the image, WPR start 1 MiB
        // below, non-WPR heap 1 MiB below that). MUST match
        // layout_from_registers' small-WPR branch - the booter validates
        // the meta against the layout the FWSEC stage published. Places
        // the native CPU-RM ACR landing outside the WPR
        // (docs/turing-cpu-rm-gsp-off-2026-11-30.md). attempt8 accepted it
        // in-system under legacy; attempt7's GSP-ON run was handoff-only and
        // the first in-system small-WPR x GSP test was rejected (2026-12-02,
        // docs/evidence/tu106-six-plm-m3-1202/). 	x-big-wpr.txt /
        // wpr = big restores the driver-exact heap.
        // TU10x driver formula (RM 615.71.09 source, issue #57): heap =
        // 8 MiB (BASE_RM) + align_1MiB(96 KiB x GiB) + 96 MiB (CLIENT),
        // osCarveout = 0 on TU102/TU106. Reproduces every hardware-verified
        // point: 8G -> 105 MiB (40HX live dump), 22G -> 107 MiB (issue #17 C
        // reference), 24G -> 107 MiB (TITAN RTX, issue #57). Replaces the
        // per-size table; the old 10G/20G rows were GA102-sourced and never
        // applied to a Turing SKU.
        let gib = (fb_size + ((1 << 30) - 1)) >> 30; // driver: ALIGN_UP64(fbSize, 1GiB) >> 30
        let hs = (8 * MB) + ((((96 << 10) * gib) + MB - 1) & !(MB - 1)) + (96 * MB);
        let ho = (layout.gsp_offset - hs) & !(MB - 1);
        let ws = ho - MB;
        if !crate::ultrafast() {
            info!(
                "WprMeta tu10x driver-exact heap: off={ho:#x} size={hs:#x} wpr_start={ws:#x} flags=0x1 (deploy marker: driver formula vs 40HX dmesg 0x1f7900000+0x6900000)"
            );
        }
        if crate::config::small_wpr_effective(true) {
            // small-WPR meta: heap 960 KiB below the image, WPR start 1 MiB
            // below the heap, non-WPR heap 1 MiB below that. Same shape as
            // the layout branch; the driver-exact heap size is NOT used.
            let sho = (layout.gsp_offset - 0xF0000) & !(MB - 1);
            let sws = sho - MB;
            let snw = sws - MB;
            if !crate::ultrafast() {
                info!(
                    "WprMeta small-WPR (Turing default): heap_off={sho:#x} wpr_start={sws:#x} nonwpr_off={snw:#x} (Cyridd recipe; ACR landing prior 0x1fdf97000)"
                );
            }
            (snw - MB, 0xF0000, sws, sho, 0xF0000, 0x1u64)
        } else {
            if !crate::ultrafast() {
                info!("WprMeta big-WPR selected (\tx-big-wpr.txt or wpr = big) - driver-exact geometry deployed");
            }
            (ws - MB, MB, ws, ho, hs, 0x1u64) // CLOCK_BOOST flag from the live dump
        }
    } else {
        (
            layout.nonwpr_start,
            layout.wpr_start - layout.nonwpr_start,
            layout.wpr_start,
            layout.heap_offset,
            layout.gsp_offset - layout.heap_offset,
            0,
        )
    };
    wr64(meta, 88, nonwpr_off); // gspFwRsvdStart
    wr64(meta, 96, nonwpr_off); // nonWprHeapOffset
    wr64(meta, 104, nonwpr_size);
    wr64(meta, 112, wpr_start);
    wr64(meta, 120, heap_off);
    wr64(meta, 128, heap_size);
    wr64(meta, 136, layout.gsp_offset);
    wr64(meta, 144, layout.boot_offset);
    wr64(meta, 152, layout.frts_offset);
    wr64(meta, 160, frts_size);
    wr64(meta, 168, layout.wpr_end);
    wr64(meta, 176, fb_size);
    wr64(meta, 184, vga_offset);
    wr64(meta, 192, fb_size - vga_offset);
    meta[241] = flags as u8; // flags (241): 0x1 = GSP_FW_FLAGS_CLOCK_BOOST
    Ok(())
}

/// Stock-signature restore: meta signature slot back to the stock DMA
/// (constitution 9.5 - the payload must never remain published).
#[cfg(feature = "tx")]
pub fn signature_restore(meta: &mut [u8], stock_dma: u64, stock_size: u64) {
    wr64(meta, 72, stock_dma);
    wr64(meta, 80, stock_size);
}

/// Selector write with read-back (unlock_610.c write_selector, 1:1).
#[cfg(feature = "tx")]
pub fn write_selector(gpu: &TxGpu, name: &str, offset: u32, unlock: u32) -> Result<(), TxError> {
    let value = gpu.read32(offset)?;
    info!("selector read: {name}={value:#x} expected_unlock={unlock:#x}");
    if value == unlock {
        return Ok(());
    }
    info!("selector write: {name}={unlock:#x}");
    gpu.write32(offset, unlock);
    let back = gpu.read32(offset)?;
    if back == unlock {
        Ok(())
    } else {
        info!("selector FAILED readback: {name}={back:#x}");
        Err(TxError::EIO)
    }
}

/// Clear a PBUS scratch witness register to 0 and verify readback == 0
/// before firing a booter pass (prevents stale-witness false positives).
#[cfg(feature = "tx")]
pub fn clear_witness(gpu: &TxGpu, addr: u32, label: &str) -> Result<(), TxError> {
    gpu.write32(addr, 0);
    let rb = gpu.pci.bar_read_u32(gpu.bar, addr as u64);
    info!("{label}: witness {addr:#010x} cleared -> readback {rb:#010x}");
    if rb != 0 {
        info!("{label}: witness {addr:#010x} did not clear to 0 (got {rb:#010x}) - refusing to fire");
        return Err(TxError::EIO);
    }
    Ok(())
}

/// Post-start wait semantics (canonical falcon_hs `wait_plm` split).
/// `Halt`: the booter returns normally and writes its status - replay runs
/// and the Ada payload (marker + halt tail gadgets, M4-verified). `PlmFlip`:
/// the GA102 V67's tail is the fill self-loop (0x0000019c) - the booter
/// NEVER halts and writes no mailbox marker; the canonical verdict is the
/// FEAT PLM cold->open transition, and a HALT observed during the wait is
/// the FAILURE sign (a normal return means the signature DMA missed the
/// stack, i.e. the exploit did not run). Issue #6: the GA106M payload run
/// flipped the PLM but was judged ETimeout on the HALT poll - an inverted
/// verdict. Mirrors tx::falcon_hs's wait_plm branch (unlock_610.c 403-424).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BooterWait {
    Halt,
    PlmFlip,
    /// Wait for the payload to write `want` (non-zero; caller clears `addr`
    /// to 0 and verifies readback before firing) to `addr` (e.g. PBUS scratch
    /// 0x1480). Used by bounded multi-pass smoke where AON FEAT_PLM stays
    /// 0xffffffff across FLR so PlmFlip would false-positive on Pass 2.
    /// Re-reads `addr` once if SEC2 halts before returning EIO.
    Witness { addr: u32, want: u32 },
}

/// SEC2 booter fire, GA10x/Ada HS variant. Portal placement (the falcon
/// DMA engine accepts 64 commands and never consumes them in this window,
/// measured on both engines), then the kernel BootFromHs tail verbatim:
/// IMEM at physical 0 with virtual tags from app_code_off (dest=imemPa=0,
/// memOff=imemVa), DMEM at 0 (the patched signature rides inside the DMEM
/// section at patch_loc - data_off), BROM PKC params, BOOTVEC=imemVa,
/// WprMeta address in the mailboxes, start, then `wait` (see BooterWait).
#[cfg(feature = "tx")]
pub fn booter_fire(
    gpu: &TxGpu,
    hdr: &BooterHdr,
    image: &[u8],
    meta_addr: u64,
    wait: BooterWait,
) -> Result<(), TxError> {
    const SEC2: u32 = crate::tx::eng::SEC2;
    let sig_dmem = hdr.patch_loc - hdr.data_off;
    // Kernel rule: every HS execute is preceded by an engine reset. After a
    // successful scrubber the BSI machine re-locks SEC2's PRI window
    // (post-halt reads go badf5620) - the reset re-opens it.
    crate::tx::falcon_reset(gpu, SEC2, crate::tx::eng::SEC2_FBIF, crate::tx::eng::SEC2_FALCON2, true)?;
    crate::tx::falcon_dma_unblock(gpu, SEC2, crate::tx::eng::SEC2_FBIF)?;
    crate::tx::falcon_authority_probe(gpu, SEC2, "SEC2");
    // Kernel BootFromHs loads ONLY the secure code segment, and lands it at
    // physical IMEM 0 (dest=imemPa=0) with virtual tags from imemVa - the
    // NS/os-code part of the image is NOT loaded at all. Our old load (NS at
    // 0 + sec at 0x100) double-tagged va 0x100: the core fetched the NS junk
    // and insta-faulted (EXCI 0x0100, TRACEPC stuck at 0x100).
    let sec = &image[hdr.app_code_off as usize..(hdr.app_code_off + hdr.app_code_size) as usize];
    crate::tx_portal::portal_load_imem(gpu, SEC2, 0, hdr.app_code_off, sec, true);
    let dmem = &image[hdr.data_off as usize..(hdr.data_off + hdr.data_size) as usize];
    crate::tx_portal::portal_load_dmem(gpu, SEC2, 0, dmem);
    gpu.write32(crate::tx::eng::SEC2_FALCON2 + 0x210, sig_dmem);
    gpu.write32(crate::tx::eng::SEC2_FALCON2 + 0x19c, hdr.engine_id);
    gpu.write32(crate::tx::eng::SEC2_FALCON2 + 0x198, hdr.ucode_id & 0xff);
    gpu.write32(crate::tx::eng::SEC2_FALCON2 + 0x180, 1); // MOD_SEL = RSA3K
    // BROM param read-back: the START drop proved SEC2 has per-register
    // write gates - verify the BROM block actually latched.
    let rom_rb = (
        gpu.read32(crate::tx::eng::SEC2_FALCON2 + 0x210)?,
        gpu.read32(crate::tx::eng::SEC2_FALCON2 + 0x19c)?,
        gpu.read32(crate::tx::eng::SEC2_FALCON2 + 0x198)?,
        gpu.read32(crate::tx::eng::SEC2_FALCON2 + 0x180)?,
    );
    info!(
        "BOOTER brom readback: PARAADDR={:#x} ENGIDMASK={:#x} UCODE_ID={:#x} MOD_SEL={:#x} (want {sig_dmem:#x}/{:#x}/{:#x}/1)",
        rom_rb.0, rom_rb.1, rom_rb.2, rom_rb.3, hdr.engine_id, hdr.ucode_id & 0xff
    );
    gpu.write32(SEC2 + 0x104, hdr.app_code_off); // BOOTVEC = imemVa
    gpu.write32(SEC2 + 0x040, meta_addr as u32);
    gpu.write32(SEC2 + 0x044, (meta_addr >> 32) as u32);
    let cpuctl = gpu.read32(SEC2 + 0x100)?;
    // EXCI clear attempt: SEC2 latches EXCI=0x01000100 across engine resets
    // (GSP clears to 0). If that latch blocks start, clearing it unlocks.
    let exci_pre = gpu.pci.bar_read_u32(gpu.bar, (SEC2 + 0x0d0) as u64);
    gpu.write32(SEC2 + 0x0d0, 0);
    let exci_post = gpu.pci.bar_read_u32(gpu.bar, (SEC2 + 0x0d0) as u64);
    let eng = gpu.pci.bar_read_u32(gpu.bar, (SEC2 + 0x000) as u64);
    info!(
        "BOOTER exci probe: pre={exci_pre:#010x} post-clear={exci_post:#010x}; ENG={eng:#010x} (cpuctl={cpuctl:#010x})"
    );
    info!(
        "BOOTER fire: sec-imem {:#x}+{:#x}@dest0 dmem {:#x}+{:#x} sig@{sig_dmem:#x} meta={meta_addr:#x} cpuctl={cpuctl:#x}",
        hdr.app_code_off, hdr.app_code_size, hdr.data_off, hdr.data_size
    );
    if cpuctl & (1 << 6) != 0 {
        gpu.write32(SEC2 + 0x130, 1 << 1);
    } else {
        gpu.write32(SEC2 + 0x100, 1 << 1);
    }
    // START-drop probe: on the GSP the same write starts the core (FWSEC
    // ran); on SEC2 the core has never shown STARTED. Read back IMMEDIATELY
    // (before any halt wait): if CPUCTL is byte-identical to the pre-start
    // value, the write was silently dropped by a PLM-class gate - the
    // single fact that redirects the whole SEC2 investigation.
    let imm0 = gpu.pci.bar_read_u32(gpu.bar, (SEC2 + 0x100) as u64);
    uefi::boot::stall(core::time::Duration::from_millis(5));
    let imm1 = gpu.pci.bar_read_u32(gpu.bar, (SEC2 + 0x100) as u64);
    info!("BOOTER start-probe: pre={cpuctl:#010x} imm={imm0:#010x} +5ms={imm1:#010x}");
    if imm0 == cpuctl && cpuctl & (1 << 6) == 0 {
        // Write appears dropped: retry once through the alias path.
        gpu.write32(SEC2 + 0x130, 1 << 1);
        let imm2 = gpu.pci.bar_read_u32(gpu.bar, (SEC2 + 0x100) as u64);
        info!("BOOTER start-probe: alias retry -> {imm2:#010x}");
    }
    let r: Result<(), TxError> = match wait {
        BooterWait::Halt => gpu.poll_us(SEC2 + 0x100, 1 << 4, 1 << 4, 5_000_000, true),
        BooterWait::PlmFlip => {
            // unlock_610.c falcon_hs wait_plm=true loop: vetted reads, the
            // PLM cold->open transition is success, HALT is -EIO. The claim
            // guard vouched the GA10x PLM closed at transaction entry
            // (classifier-based since the PR #65 adoption), so ANY open read
            // here is the payload's flip — including one that out-ran this
            // loop's first read: the signature DMA is a single ~64KB burst
            // (tens of µs) and the ROP chain is short, so sub-read-latency
            // flips are structural, not flaky (issues #6/#11/#37).
            let entry = gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::FEAT_PLM as u64);
            info!("BOOTER wait_plm: first-read FEAT_PLM={entry:#010x} (claim guard vouched closed at entry; open here = payload out-ran the verdict read)");
            let mut verdict = Err(TxError::ETimeout { tolerated: false });
            let max_iters = 5_000_000 / 75 + 1;
            for i in 0..max_iters {
                let engine = gpu.pci.bar_read_u32(gpu.bar, (SEC2 + 0x100) as u64);
                if engine == !0u32 || engine & 0xffff_0000 == 0xbadf_0000 {
                    verdict = Err(TxError::ENodev);
                    break;
                }
                let plm = gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::FEAT_PLM as u64);
                if plm == !0u32 {
                    if entry != !0u32 {
                        info!("BOOTER wait_plm: PLM flip {entry:#010x} -> 0xffffffff after ~{}us - payload executed (booter stays in the fill self-loop; no halt will follow)", i * 75);
                    } else {
                        info!("BOOTER wait_plm: PLM already open at the first verdict read - payload out-ran the verdict (issues #6/#11/#37 race); claim guard vouched closed at entry - success");
                    }
                    verdict = Ok(());
                    break;
                }
                if engine & (1 << 4) != 0 {
                    info!("BOOTER wait_plm: early PLM failed - the booter halted WITHOUT flipping the PLM (signature DMA missed the stack): cpuctl={engine:#010x} plm={plm:#010x} entry={entry:#010x}");
                    verdict = Err(TxError::EIO);
                    break;
                }
                uefi::boot::stall(core::time::Duration::from_micros(75));
            }
            verdict
        }
        BooterWait::Witness { addr, want } => {
            let entry = gpu.pci.bar_read_u32(gpu.bar, addr as u64);
            info!(
                "BOOTER wait_witness: addr={addr:#010x} first-read={entry:#010x} want={want:#010x}"
            );
            let mut verdict = Err(TxError::ETimeout { tolerated: false });
            let max_iters = 5_000_000 / 75 + 1;
            for i in 0..max_iters {
                let engine = gpu.pci.bar_read_u32(gpu.bar, (SEC2 + 0x100) as u64);
                if engine == !0u32 || (engine & 0xffff_0000) == 0xbadf_0000 {
                    verdict = Err(TxError::ENodev);
                    break;
                }
                let val = gpu.pci.bar_read_u32(gpu.bar, addr as u64);
                if val == !0u32 || (val & 0xffff_0000) == 0xbadf_0000 {
                    verdict = Err(TxError::ENodev);
                    break;
                }
                if val == want {
                    info!(
                        "BOOTER wait_witness: addr={addr:#010x} matched {want:#010x} after ~{}us (cpuctl={engine:#010x})",
                        i * 75
                    );
                    verdict = Ok(());
                    break;
                }
                if engine & (1 << 4) != 0 {
                    let final_val = gpu.pci.bar_read_u32(gpu.bar, addr as u64);
                    if final_val == want {
                        info!(
                            "BOOTER wait_witness: addr={addr:#010x} matched {want:#010x} at HALT after ~{}us (cpuctl={engine:#010x})",
                            i * 75
                        );
                        verdict = Ok(());
                    } else {
                        info!(
                            "BOOTER wait_witness: early halt without witness match (addr={addr:#010x} got={final_val:#010x} want={want:#010x} cpuctl={engine:#010x})"
                        );
                        verdict = Err(TxError::EIO);
                    }
                    break;
                }
                uefi::boot::stall(core::time::Duration::from_micros(75));
            }
            verdict
        }
    };
    let cpuctl_now = gpu.pci.bar_read_u32(gpu.bar, (SEC2 + 0x100) as u64);
    let mbox0 = gpu.pci.bar_read_u32(gpu.bar, (SEC2 + 0x40) as u64);
    let exci = gpu.pci.bar_read_u32(gpu.bar, (SEC2 + 0x0d0) as u64);
    // VRAM-staging audit: if we switched the aperture to LOCAL_FB pre-start,
    // this tells us whether it survived to the end (0x114) or was re-set to
    // coherent sysmem (0x115) somewhere between our write and the meta DMA -
    // the difference decides whether VRAM staging is architecturally
    // reachable at all.
    let trans_now = gpu.read32(crate::tx::eng::SEC2_FBIF).unwrap_or(0);
    info!("BOOTER forensic: CPUCTL={cpuctl_now:#010x} MAILBOX0={mbox0:#010x} EXCI={exci:#010x} TRANSCFG={trans_now:#010x}");
    r?;
    Ok(())
}

/// SEC2 booter fire, Turing BOOT_DIRECT variant (kernel_gsp_falcon_tu102.c
/// s_prepareHsFalconDirect + kgspExecuteHsFalcon_TU102 tail). No HS
/// bootstrap, no DMA: the image is portal-copied into SEC2 IMEM/DMEM
/// (non-secure part at 0, secure part at ALIGN_UP(ns_size,256), DMEM at 0),
/// BOOTVEC=0, mailboxes carry the WprMeta address; success = HALT with
/// mailbox0 == 0. Turing BOOT_DIRECT semantics (cmp50hx
/// booter_load_tu102_direct v60-v62, proven on 40HX/50HX): the wrapper does
/// the full B-reset itself - falcon_reset (BCR=Falcon on RISC-V-capable
/// engines), FALCON_RM = chipId0, FBIF unblock - then port-loads. The meta
/// address is above 4GB by default (dma_alloc high staging, issues
/// #14/#16: sub-4GB meta reads get LOCKED by some Turing cards with booter
/// exit 0x91; the driver stages at 0x110BB0000 and passes a 64-bit mailbox
/// pair) - \tx-low-staging.txt reverts for A/B.
#[cfg(feature = "tx")]
pub fn booter_fire_direct(gpu: &TxGpu, hdr: &BooterHdr, image: &[u8], meta_dma: u64) -> Result<(), TxError> {
    const FALCON_CPUCTL: u32 = 0x100;
    const FALCON_BOOTVEC: u32 = 0x104;
    const FALCON_MAILBOX0: u32 = 0x040;
    const FALCON_MAILBOX1: u32 = 0x044;
    // START is BIT 1 (0x2) - NV_PFALCON_FALCON_CPUCTL_STARTCPU_TRUE (cmp50hx
    // line 353, and the same value the proven fwsec_ignite/booter_fire write).
    // The stub this replaced carried 0x1: a no-op on the chip, so the booter
    // NEVER STARTED across attempts 6-9 - the HALT poll passed trivially on
    // the post-reset halted state and every downstream verdict was vacuous.
    const CPUCTL_START: u32 = 0x2;
    let base = crate::tx::eng::SEC2;

    crate::tx::falcon_reset(gpu, base, crate::tx::eng::SEC2_FBIF, crate::tx::eng::SEC2_FALCON2, false)?;
    let chip = gpu.read32(0x0)?; // PMC_BOOT_0
    gpu.write32(base + 0x084, chip); // FALCON_RM = chipId0
    crate::tx::falcon_dma_unblock(gpu, base, crate::tx::eng::SEC2_FBIF)?;

    let ns = &image[hdr.imem_ns_off as usize..(hdr.imem_ns_off + hdr.imem_ns_size) as usize];
    crate::tx_portal::portal_load_imem(gpu, base, 0, hdr.imem_ns_off, ns, false);
    let place = sec_placement(hdr);
    let sec = &image[hdr.app_code_off as usize..(hdr.app_code_off + hdr.app_code_size) as usize];
    crate::tx_portal::portal_load_imem(gpu, base, place.dest, place.tag, sec, true);
    let dmem = &image[hdr.data_off as usize..(hdr.data_off + hdr.data_size) as usize];
    crate::tx_portal::portal_load_dmem(gpu, base, 0, dmem);
    portal_audit(gpu, hdr, image, &place);

    // BOOTVEC = start of non-secure code (the NS stub entry); mailboxes =
    // WprMeta phys addr.
    gpu.write32(base + FALCON_BOOTVEC, 0);
    gpu.write32(base + FALCON_MAILBOX0, meta_dma as u32);
    gpu.write32(base + FALCON_MAILBOX1, (meta_dma >> 32) as u32);
    info!(
        "BOOTER-DIRECT: fire meta dev={meta_dma:#x} mbox0={:#010x} mbox1={:#010x}",
        meta_dma as u32,
        meta_dma >> 32
    );
    // Alias probe + START-drop probe, mirroring the proven booter_fire: an
    // ALIAS_EN core must be started through +0x130, and a silently-dropped
    // START (the AD107M signature) must be caught BEFORE the HALT poll -
    // which otherwise passes trivially on the still-halted core.
    let cpuctl_pre = gpu.read32(base + FALCON_CPUCTL)?;
    if cpuctl_pre & (1 << 6) != 0 {
        gpu.write32(base + 0x130, 1 << 1);
    } else {
        gpu.write32(base + FALCON_CPUCTL, CPUCTL_START);
    }
    let imm0 = gpu.pci.bar_read_u32(gpu.bar, (base + FALCON_CPUCTL) as u64);
    uefi::boot::stall(core::time::Duration::from_millis(5));
    let imm1 = gpu.pci.bar_read_u32(gpu.bar, (base + FALCON_CPUCTL) as u64);
    info!("BOOTER-DIRECT start-probe: pre={cpuctl_pre:#010x} imm={imm0:#010x} +5ms={imm1:#010x}");
    // Mid-run DMEM sampler: the booter's sanitize pass (0xdead5ec2) wipes
    // every forensic trace before a post-halt read - attempt 11 proved that.
    // Sample DMEM[0x600] WHILE the core runs: the payload's fill dword
    // 0x4a7 appearing there is direct evidence the signature DMA landed
    // (meta accepted); 0xdead5ec2 appearing means sanitize reached it
    // without a payload landing (meta rejected upstream).
    let mut dma_landed = false;
    let mut sanitized = false;
    // cmp50hx v2.69: intermediate booter mailbox codes are overwritten by
    // the final status (e.g. 0x91) before halt - the only window is live
    // polling. Log every observed mailbox transition with its sample index
    // (first iteration also proves our written input actually stuck).
    let mut mbox_prev = (u32::MAX, u32::MAX);
    let mut mbox_log_count = 0u32;
    for i in 0..4000u32 {
        let m0 = gpu.pci.bar_read_u32(gpu.bar, (base + FALCON_MAILBOX0) as u64);
        let m1 = gpu.pci.bar_read_u32(gpu.bar, (base + FALCON_MAILBOX1) as u64);
        if (m0, m1) != mbox_prev {
            mbox_prev = (m0, m1);
            if mbox_log_count < 24 {
                if !crate::ultrafast() {
                    info!("BOOTER-DIRECT: mbox live @sample {i}: mbox0={m0:#010x} mbox1={m1:#010x}");
                }
                mbox_log_count += 1;
            }
        }
        gpu.write32(base + 0x1c0, 0x600);
        let v = gpu.read32(base + 0x1c4)?;
        gpu.write32(base + 0x1c0, 0);
        if v == 0x0000_04a7 {
            info!("BOOTER-DIRECT: *** PAYLOAD LANDED: DMEM[0x600]=0x4a7 at sample {i} ***");
            dma_landed = true;
            break;
        }
        if v == 0xdead_5ec2 && !sanitized {
            // Record the first sanitize sighting but KEEP WATCHING: the
            // 2026-12-01 six-direct rounds (#1/#2) both broke here at
            // sample 0 and went blind - if the stock order is
            // sanitize-buffer-then-signature-DMA, a late DMA lands after
            // this point and the old break hid it. The verdict now
            // separates "sanitize only, watched to the end" from "never
            // watched".
            if !crate::ultrafast() {
                info!(
                    "BOOTER-DIRECT: sanitize reached DMEM[0x600] at sample {i} - continuing to watch for a late signature DMA"
                );
            }
            sanitized = true;
        }
        let halted = gpu.pci.bar_read_u32(gpu.bar, (base + FALCON_CPUCTL) as u64) & 0x10 != 0;
        if halted {
            if !crate::ultrafast() {
                info!("BOOTER-DIRECT: core halted at sample {i}, DMEM[0x600]={v:#010x}");
            }
            break;
        }
        uefi::boot::stall(core::time::Duration::from_micros(500));
    }
    if !crate::ultrafast() {
        info!("BOOTER-DIRECT: mid-run sampler verdict: dma_landed={dma_landed} sanitized_only={sanitized}");
    }
    if imm0 == cpuctl_pre && cpuctl_pre & (1 << 6) == 0 {
        gpu.write32(base + 0x130, 1 << 1);
        let imm2 = gpu.pci.bar_read_u32(gpu.bar, (base + FALCON_CPUCTL) as u64);
        info!("BOOTER-DIRECT start-probe: alias retry -> {imm2:#010x}");
    }
    // Wait for HALT (CPUCTL bit4); read-back of mailbox0 is the verdict.
    gpu.poll_us(base + FALCON_CPUCTL, 0x10, 0x10, 5_000_000, false)
        .or(Err(TxError::ETimeout { tolerated: false }))?;
    let mbox0 = gpu.read32(base + FALCON_MAILBOX0)?;
    let mbox1 = gpu.read32(base + FALCON_MAILBOX1)?;
    let exci = gpu.read32(base + 0x0d0)?;
    info!(
        "BOOTER-DIRECT: halted, mailbox0={mbox0:#x} mailbox1={mbox1:#x} exci={exci:#010x}"
    );
    log_exci_decode(exci);
    log_mailbox_verdict(mbox0);
    // Post-halt FBIF audit (issue #1's arbitration read): 0x115/0x190 are
    // the values we programmed at fire time; anything else means the booter
    // itself reprogrammed SEC2's aperture before dying - a strong
    // localization signal for where the rejection happened.
    let trans_post = gpu.read32(crate::tx::eng::SEC2_FBIF)?;
    let ctl_post = gpu.read32(crate::tx::eng::SEC2_FBIF + 0x24)?;
    if !crate::ultrafast() {
        info!(
            "BOOTER-DIRECT: post-halt SEC2 FBIF TRANSCFG0={trans_post:#010x} CTL={ctl_post:#010x} (fire-time 0x115/0x190)"
        );
    }
    // DMEM forensics - the meta-acceptance discriminator. If the booter
    // ACCEPTED the meta, it DMA'd sigSize bytes from our signature buffer
    // to DMEM 0x600: the fill dword 0x4a7 (and the payload's frame values)
    // must now sit in DMEM. If it REJECTED the meta, those words keep the
    // booter's own init residue. Read via the same DMEM ports the loader
    // used, with a per-word offset write (no auto-increment on readback).
    let dmem_words = [0x600u32, 0x6140, 0xff38, 0xff4c, 0xff50, 0x200];
    for w in dmem_words {
        gpu.write32(base + 0x1c0, w);
        let v = gpu.read32(base + 0x1c4)?;
        gpu.write32(base + 0x1c0, 0);
        if !crate::ultrafast() {
            info!("BOOTER-DIRECT: DMEM[{w:#06x}] = {v:#010x}");
        }
    }
    if dma_landed {
        info!("BOOTER-DIRECT: DMEM verdict: signature DMA LANDED (fill 0x4a7 seen) - booter entered canary/ROP territory");
    } else if !crate::ultrafast() {
        info!("BOOTER-DIRECT: DMEM verdict: signature DMA never landed - the 0x4a7 fill check is V67-SPECIFIC: in replay mode, or when sanitize wins the race to the sample point, this is NOT a rejection signal (#14/#90 field-proven false negatives; #90's PLM opened and selectors landed with this exact verdict)");
    }
    // Turing BOOT_DIRECT halt shapes (sixth TU106 fire + issues #14/#16):
    // the mailboxes carry the 64-bit WprMeta address as INPUT. A healthy
    // early halt leaves that address in mailbox0; a report_status path
    // OVERWRITES it with a code. 0x91 = meta/staging rejection family
    // (cmp50hx/chenxluo exit-0x91 dictionary: meta layout broken, WPR2
    // down, or sub-4GB sysmem reads locked). Neither shape alone proves
    // success; the verdict lands in verify_execution_tu10x (EXCI + WPR2 +
    // PLM-locked + boot-stage scratch).
    if !crate::ultrafast() {
        info!("BOOTER-DIRECT: verdict deferred to POST-BOOT (mailbox0 may be input carrier or status code)");
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// TU10x booter forensics (branch diag/tu10x-forensics, 2026-10-31).
//
// Three instruments for the 0x91 family (docs/tu10x-booter-0x91-matrix.md):
//  - placement logging + placement switches: PR #67's diagnostic shape
//    (Catnip202X), field-proven by issue #62's D/E rounds (the only axis
//    that ever moved EXCI);
//  - a full portal readback audit before START: the old verify covered
//    exactly one IMEM word and one DMEM word;
//  - EXCI / mailbox0 decoders built from the NS-stub disassembly
//    (docs/tu10x-booter-nsstub-disasm.md) and the authoritative EXCI
//    bitfields (open-gpu-kernel-modules dev_soe_ip.h, NV_SOE_FALCON_EXCI).
// The sim-side table copy lives in sim/src/booter_diag.rs - keep both in
// sync when the dictionary grows.
// ---------------------------------------------------------------------------

/// EXCAUSE[24:20] names (NV_SOE_FALCON_EXCI_EXCAUSE_*, Falcon IP common).
pub fn exci_cause_name(cause: u32) -> &'static str {
    match cause {
        0..=3 => "TRAPn",
        0x08 => "ILL_INS",
        0x09 => "INV_INS",
        0x0a => "MISS_INS",
        0x0b => "DHIT_INS",
        0x0d => "SP_OVERFLOW",
        0x0f => "BRKPT_INS",
        0x10 => "DMEM_MISS_INS",
        0x11 => "DMEM_DHIT_INS",
        0x12 => "DMEM_PAFAULT_INS",
        0x13 => "DMEM_PERMISSION_INS",
        0x15 => "BROM_CALL_INS",
        0x16 => "KMEM_VIOLATION_INS",
        0x17 => "BMEM_PERMISSION_INS",
        _ => "unknown",
    }
}

/// EXCI decode line with the corrected bit reading: EXCAUSE is [24:20]
/// (0x00900100 = EXPC 0x100 + INV_INS(9), NOT the previously annotated
/// 0x10/DMEM_MISS_INS), and 0x00900100 also appears in fully successful
/// runs (travis guarded evidence pack, all three attempts) - it is the
/// secure stage's terminal self-kill residue, not a verdict by itself.
fn log_exci_decode(exci: u32) {
    if crate::ultrafast() {
        return;
    }
    let expc = exci & 0x000f_ffff;
    let cause = (exci >> 20) & 0x1f;
    info!(
        "BOOTER: EXCI decode: EXPC={expc:#x} EXCAUSE={cause:#x} ({}) - also seen in successful runs, not a verdict by itself",
        exci_cause_name(cause)
    );
}

/// Post-halt mailbox0 dictionary v3 (NS-stub disassembly + GA-line plaintext
/// RE, docs/booter-secure-re-keychain.md §6): the stub writes 0x31 right
/// before `lcall 0x100` into the secure entry, the secure stage writes its
/// own codes after that. GA-line instruction-level findings (advisory for TU
/// until the TU debug key surfaces the TU listing): 0x89 = meta magic
/// mismatch on the live-WPR2 rebuild, 0x8a = descriptor field mismatch, 0x91
/// = WPR-window geometry check failed (64-bit delta vs the 0x1fa824/28
/// registers must be exactly 1 MiB), 0xb = RSASSA-PSS final-hash mismatch
/// (and a signature-struct param id), 0x11-class small values = sig-struct
/// GetParam ids (enable-field/expected-value-table). The secure code RAN in
/// every non-0x31 non-zero case.
pub fn mailbox0_verdict(mbox0: u32) -> &'static str {
    match mbox0 {
        0x31 => "NS-stub pre-secure marker (final) - the secure entry never executed (placement/entry-level failure)",
        0x0 => "secure-stage success status (replay chains also end here)",
        0x89..=0x90 => "meta validation family (GA RE: 0x89 magic mismatch, 0x8a field mismatch on the live-WPR2 rebuild; also the classic DMA-readback mismatch)",
        0x91 => "WPR-window geometry check failed (GA RE: desc-vs-live-0x1fa824/28 delta must be exactly 1 MiB) - the race-fix mechanism; the secure code RAN and rejected",
        0x11 | 0x0b => "signature/verify parameter-domain code (GA RE: 0x0b = PSS final-hash mismatch or sig-struct param id; 0x11 = expected-value-table param id) - meta checks PASSED, death is at/after signature verification; exact TU mapping pending TU debug key",
        _ => "input-carrier residue or unknown",
    }
}

fn log_mailbox_verdict(mbox0: u32) {
    info!("BOOTER: mailbox0 verdict: {mbox0:#x} - {}", mailbox0_verdict(mbox0));
}

/// Secure-segment placement resolver + BOOTER-PLACE log. The default is
/// byte-identical to the field-proven placement (dest and tag are two
/// quantities that happen to be equal; shape credits PR #67, Catnip202X,
/// field-tested in issue #62's D/E rounds). The \tx-sec-base.txt dest/tag
/// override and the \tx-bootvec-sec.txt secure-entry bootvec were retired
/// 2026-11-25 - nsstub-season research knobs, the header-derived default
/// is the shipped shape.
struct SecPlacement {
    dest: u32,
    tag: u32,
}

fn sec_placement(hdr: &BooterHdr) -> SecPlacement {
    let default_dest = hdr.imem_ns_size.div_ceil(256) * 256;
    let p = SecPlacement { dest: default_dest, tag: hdr.app_code_off };
    info!(
        "BOOTER-PLACE: ns 0x0+{:#x} -> dest 0 tag 0x0 | sec {:#x}+{:#x} -> dest {:#x} tag {:#x} (default dest {:#x}, tag==dest: {}) | bootvec 0x0 (ns stub)",
        hdr.imem_ns_size, hdr.app_code_off, hdr.app_code_size, p.dest, p.tag, default_dest,
        p.tag == p.dest
    );
    p
}

/// Full portal readback audit BEFORE START (both fire paths). Walks the NS
/// stub, the whole secure segment and the DMEM head word-by-word through the
/// same read ports the loader uses, FNV-1a-hashing against the image bytes.
/// The secure segment is AES ciphertext on disk (entropy 7.96) - a MATCH
/// proves the portal write landed bit-exact, so a later INV_INS at the
/// entry is a fetch/decrypt-side difference, not a lost write. A DENIED
/// secure readback (badf/all-ones) is an observation, not a failure.
fn portal_audit(gpu: &TxGpu, hdr: &BooterHdr, image: &[u8], p: &SecPlacement) {
    const IMEMC: u32 = 0x180;
    const IMEMD: u32 = 0x184;
    const DMEMC: u32 = 0x1c0;
    const DMEMD: u32 = 0x1c4;
    let base = crate::tx::eng::SEC2;
    let fnv = |h: u32, w: u32| (h ^ w).wrapping_mul(0x0100_0193);
    let denied = |v: u32| v == u32::MAX || (v & 0xffff_0000) == 0xbadf_0000;

    // NS stub: VA 0..ns_size must read back exactly (it is what the core
    // executes first - a mismatch here is fatal evidence on its own).
    let ns = &image[hdr.imem_ns_off as usize..(hdr.imem_ns_off + hdr.imem_ns_size) as usize];
    let (mut h, mut ok, mut denied_at) = (0x811c_9dc5u32, true, u32::MAX);
    for w in 0..(ns.len() / 4) {
        gpu.write32(base + IMEMC, (w * 4) as u32);
        let v = gpu.read32(base + IMEMD).unwrap_or(u32::MAX);
        if denied(v) { denied_at = (w * 4) as u32; break; }
        if v != u32::from_le_bytes(ns[w * 4..w * 4 + 4].try_into().unwrap()) && ok {
            ok = false;
            info!("BOOTER-AUDIT: ns first mismatch at va {:#x}: got {v:#010x}", w * 4);
        }
        h = fnv(h, v);
    }
    if denied_at != u32::MAX {
        info!("BOOTER-AUDIT: ns readback DENIED at va {denied_at:#x} (read port refused)");
    } else {
        info!("BOOTER-AUDIT: ns readback {} (fnv {:010x})", if ok { "MATCH" } else { "MISMATCH" }, h);
    }

    // Secure segment: ciphertext we wrote - expect it back bit-exact.
    let sec = &image[hdr.app_code_off as usize..(hdr.app_code_off + hdr.app_code_size) as usize];
    let (mut h, mut ok, mut denied_at) = (0x811c_9dc5u32, true, u32::MAX);
    for w in 0..(sec.len() / 4) {
        gpu.write32(base + IMEMC, p.dest + (w * 4) as u32);
        let v = gpu.read32(base + IMEMD).unwrap_or(u32::MAX);
        if denied(v) { denied_at = p.dest + (w * 4) as u32; break; }
        if v != u32::from_le_bytes(sec[w * 4..w * 4 + 4].try_into().unwrap()) && ok {
            ok = false;
            info!("BOOTER-AUDIT: sec first mismatch at va {:#x}: got {v:#010x}", p.dest + (w * 4) as u32);
        }
        h = fnv(h, v);
    }
    if denied_at != u32::MAX {
        info!("BOOTER-AUDIT: sec readback DENIED at va {denied_at:#x} - Turing secure pages return the scrub pattern on NS reads (field-proven on success machines, issue #62 R1: same poison, same fnv); not a verdict");
    } else {
        info!("BOOTER-AUDIT: sec readback {} (fnv {:010x}, {:x} bytes walked) - Turing secure pages return the scrub pattern on NS reads (field-proven on success machines); not a verdict, ns/dmem lines are", if ok { "MATCH" } else { "MISMATCH" }, h, sec.len());
    }

    // DMEM head: first 256B of the data segment.
    let dmem = &image[hdr.data_off as usize..(hdr.data_off + hdr.data_size) as usize];
    let (mut h, mut ok) = (0x811c_9dc5u32, true);
    for w in 0..64u32 {
        gpu.write32(base + DMEMC, w * 4);
        let v = gpu.read32(base + DMEMD).unwrap_or(u32::MAX);
        if v != u32::from_le_bytes(dmem[(w * 4) as usize..(w * 4 + 4) as usize].try_into().unwrap()) && ok {
            ok = false;
            info!("BOOTER-AUDIT: dmem first mismatch at {:#x}: got {v:#010x}", w * 4);
        }
        h = fnv(h, v);
    }
    info!("BOOTER-AUDIT: dmem readback {} (fnv {:010x})", if ok { "MATCH" } else { "MISMATCH" }, h);
}

/// Booter status codes 0x89-0x90 belong to `wpr_desc_validate` (cmp170hx
/// falcon-and-booter status table; 0x8e/0x8f are that function's later
/// 0x1ffff-alignment and 0xfff-field checks): the WprMeta the booter
/// DMA-read back did not match what we packed. The booter stage is the
/// transaction's first host-DMA consumer, and issue #1 (28E1, AMD desktop)
/// traced exactly this failure to firmware IOMMU (AMD-Vi) translation
/// during boot services - resolved by disabling it. SVM (AMD-V) verified
/// harmless with it on (R9000P 7945HX); Intel VT-x/VT-d likewise.
///
/// The CPU-side readback of the meta page turns the inference into direct
/// evidence: our pack is a plain DRAM store, so an intact magic while the
/// booter reports a bad descriptor pins the fault on the device-to-host
/// read path (firmware IOMMU remap). A corrupt magic instead indicts the
/// buffer itself - our bug, not the platform.
fn wpr_desc_rejected_hint(mbox0: u32, meta: &[u8]) {
    // 0x91 (GA-line RE, keychain §6.5): the secure code compared its meta
    // descriptor against the LIVE WPR2 registers and the 64-bit window delta
    // was not exactly 1 MiB - v2.1.8 waits for FWSEC HALT by default so this
    // now indicates a genuinely inconsistent WPR2 state, not the race.
    if mbox0 == 0x91 {
        info!("POST-BOOT: status 0x91 = WPR-window geometry rejection (GA plaintext RE: descriptor vs live 0x1fa824/28 delta must be exactly 1 MiB)");
        info!("POST-BOOT: with the v2.1.8 GSP-HALT gate this is no longer the old race - capture BOOTER-AUDIT lines and the GSP-HALT gate timing; \\tx-no-gsp-halt-gate.txt can A/B the legacy path");
    }
    if mbox0 == 0x31 {
        info!("POST-BOOT: status 0x31 = NS-stub pre-secure marker (final) - the secure entry never executed (placement/entry level, see PR #67 D/E rounds)");
    }
    // Full 256B meta dump (issue #91): the booter validates this page against
    // the LIVE WPR2 registers (GA/TU plaintext RE: magic @0x00/0x04, format
    // @0x08, signature address @0x48, +0xac descriptor field, +0xf8/0xfc must
    // be 0xa0a0a0a0). The booter's sanitize wipes DMEM on death, so the HOST
    // view of the published page paired with the GSP-HALT gate's live-register
    // line is the actionable A/B pair for cross-machine comparison.
    if (0x89..=0x91).contains(&mbox0) && meta.len() >= 256 {
        info!("POST-BOOT: META dump (published page, host view; booter-relevant: +0x00 magic, +0x48 sig addr, +0xac field, +0xf8 = 0xa0a0a0a0):");
        for row in 0..8usize {
            let mut w = [0u32; 8];
            for (i, word) in w.iter_mut().enumerate() {
                let at = row * 32 + i * 4;
                *word = u32::from_le_bytes(meta[at..at + 4].try_into().unwrap());
            }
            info!(
                "POST-BOOT: META[{:#05x}]: {:08x} {:08x} {:08x} {:08x} {:08x} {:08x} {:08x} {:08x}",
                row * 32, w[0], w[1], w[2], w[3], w[4], w[5], w[6], w[7]
            );
        }
    }
    if (0x89..=0x90).contains(&mbox0) {
        info!("POST-BOOT: status 0x89-0x90 = WPR descriptor (WprMeta) rejected on DMA readback");
        info!("POST-BOOT: known causes (>=3, issue #74 rounds 15-28): 1) a bridge on the path without bus master (check the DMA-PATH lines; PR #5 family), 2) the meta address in a band this platform cannot DMA (>=4GiB on TB tunnels; the mirror-image sub-4GB booter locks also land here), 3) firmware IOMMU (AMD-Vi) remap - try it OFF (SVM/AMD-V and Intel VT-x/VT-d are verified harmless)");
        if meta.len() >= 16 {
            let got = rd64(meta, 0);
            if got == WPR_META_MAGIC {
                info!("POST-BOOT: CPU readback of the meta page: magic intact ({got:#018x}) - our write landed in DRAM, the booter's DMA read is what came back garbage");
            } else {
                info!("POST-BOOT: CPU readback of the meta page: magic CORRUPT (got {got:#018x}, want {:018x}) - buffer-side problem, not platform DMA", WPR_META_MAGIC);
            }
        }
    }
}

/// Execution verdict. Payload mode: family-dependent. GA102 (canonical V67,
/// single FEAT PLM write + fill self-loop tail): the PLM flip is the whole
/// verdict - no mailbox marker exists. Ada (default FEAT_PLM + XVE_PLM +
/// RECONFIG_PLM six-write payload): the FEAT read-back, both OVR/XVE gate
/// read-backs and the mailbox marker; WPRCFG/FBPA/WPR stay stock and are
/// informational only. Chain-replay mode (stock booter): the booter's own
/// status (mailbox0 == 0, kernel s_executeBooterUcode semantics) plus WPR2
/// still up - the stock booter never touches the PLM selectors, so demanding
/// unlock values here would fail a correct run. `meta` is the host view of
/// the published WprMeta DMA page, for the failure-path readback in
/// `wpr_desc_rejected_hint`.
#[cfg(feature = "tx")]
pub fn verify_execution(gpu: &TxGpu, family: &str, payload_mode: bool, meta: &[u8]) -> Result<(), TxError> {
    let plm = gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::FEAT_PLM as u64);
    let ss0 = gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::FEAT_SS0 as u64);
    let ss1 = gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::FEAT_SS1 as u64);
    info!("POST-BOOT: FEAT_PLM={plm:#x} SS0={ss0:#x} SS1={ss1:#x}");
    // Factory compute-throttle readout, sampled BEFORE the selector writes:
    // on Turing the FEAT cluster is PL0-locked (open-questions #1), so a
    // payload-opened PLM is the first readable moment - and once write_selector
    // runs, FEAT_READOUT_1 reflects our unlock values and the factory state is
    // gone. Replay mode keeps it as the negative control (expected: still
    // badf-locked, the stock booter never opens the FEAT PLM).
    let readout1 = gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::FEAT_READOUT_1 as u64);
    info!("POST-BOOT: FACTORY FEAT_READOUT_1={readout1:#010x} (0 = full speed; badf5040 = PLM still closed)");
    let mbox0 = gpu.pci.bar_read_u32(gpu.bar, (crate::tx::eng::SEC2 + 0x40) as u64);
    let wpr_hi = gpu.pci.bar_read_u32(gpu.bar, 0x001f_a828);
    info!("POST-BOOT: SEC2 MAILBOX0={mbox0:#010x} WPR2_HI={wpr_hi:#x}");
    // The multi-write witness registers (the pivot-lane depth markers on
    // 0x1480/0x1484 and the tu102-style 0x1488): read them HERE, before the
    // success-path FLR wipes the volatile scratch (the GA102 lane FLRs
    // after the stock-signature restore, so a post-Windows ssdiag never
    // sees these). GA106 semantics of 0x1480 are unverified (borrowed from
    // the Turing PBUS layout), so the values log raw: the planted witness
    // constant = the walk reached that slot; a mid-walk residue or 0/badf
    // = the depth it died at.
    let wit0 = gpu.pci.bar_read_u32(gpu.bar, 0x0000_1480);
    let wit1 = gpu.pci.bar_read_u32(gpu.bar, 0x0000_1484);
    let wit2 = gpu.pci.bar_read_u32(gpu.bar, 0x0000_1488);
    let wit3 = gpu.pci.bar_read_u32(gpu.bar, 0x0000_148c);
    info!("POST-BOOT: WITNESS 0x1480={wit0:#010x} 0x1484={wit1:#010x} 0x1488={wit2:#010x} 0x148c={wit3:#010x} (pre-FLR; 0x1488/0x148c = the six-recipes-ctrl probe's A/V targets - planted 0xC0DE00xx values = the walk reached that slot with the right alignment)");
    if !payload_mode {
        if mbox0 != 0 {
            info!("POST-BOOT: booter status {mbox0:#x} (nonzero = failed)");
            wpr_desc_rejected_hint(mbox0, meta);
            return Err(TxError::EIO);
        }
        if wpr_hi >> 4 == 0 {
            info!("POST-BOOT: WPR2 down after stock boot");
            return Err(TxError::EIO);
        }
        return Ok(());
    }
    if plm != 0xffff_ffff {
        info!("POST-BOOT: PLM still locked - the payload's gate writes did not happen");
        wpr_desc_rejected_hint(mbox0, meta);
        return Err(TxError::EIO);
    }
    let wprcfg = gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::WPRCFG_PLM as u64);
    let fbpa = gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::FBPA_PLM as u64);
    let wpr = gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::WPR_PLM as u64);
    info!("POST-BOOT: WPRCFG={wprcfg:#x} FBPA={fbpa:#x} WPR={wpr:#x} (informational on Ada default)");
    if family == "ga102" {
        // GA102 canonical payload: ONE write (FEAT_OVR_PLM). The ga102
        // patched-word table (assets payload.rs) carries no marker and no
        // WPRCFG/FBPA/WPR writes; those logs are informational here. The
        // SS0/SS1 selectors follow host-side from the open PLM (issue #6).
        return Ok(());
    }
    // Ada default payload: FEAT_PLM + XVE_PLM + RECONFIG_PLM (six-write
    // grammar, three unique writes padded with RECONFIG_PLM + marker).
    // The legacy WPR_CFG/FBPA/WPR/FEAT four-write chain and the former
    // \tx-ada-feat-only.txt marker are retired; WPRCFG/FBPA/WPR are left at
    // stock and are logged only.
    let xve_plm = gpu.pci.bar_read_u32(gpu.bar, 0x0008_8ff4);
    let reconf_plm = gpu.pci.bar_read_u32(gpu.bar, 0x0082_00d8);
    info!(
        "POST-BOOT: Ada gates FEAT_PLM={plm:#x} XVE_PLM(0x88ff4)={xve_plm:#x} RECONFIG_PLM(0x8200d8)={reconf_plm:#x}"
    );
    if xve_plm != 0xffff_ffff || reconf_plm != 0xffff_ffff {
        info!(
            "POST-BOOT: Ada default payload must open FEAT_PLM+XVE_PLM+RECONFIG_PLM (got FEAT={plm:#x} XVE={xve_plm:#x} RECONFIG={reconf_plm:#x}) - regenerate the stick with the current assets (v67-ad102-four-plm.bin)"
        );
        wpr_desc_rejected_hint(mbox0, meta);
        return Err(TxError::EIO);
    }
    if mbox0 != 0x67b0_0001 {
        info!("POST-BOOT: mailbox0 marker={mbox0:#x}");
        wpr_desc_rejected_hint(mbox0, meta);
        return Err(TxError::EIO);
    }
    Ok(())
}

/// POST-GOP state readback (issue #164). Purely observational, default-on
/// from v2.1.11: the console rebuild in tx hands the card's OWN GOP driver
/// to StartImage AFTER the POST-FLR verification, so before this probe the
/// last readback predates a driver load. A gate that is shut (or selectors
/// that are gone) here means the loss happened BEFORE bootmgfw and the
/// Windows driver path is excluded for that boot; an intact state here that
/// is gone in Windows puts the driver pass back on the hook. Never fails the
/// transaction - the reconnect itself is already delivered by this point.
#[cfg(feature = "tx")]
pub fn probe_post_console(
    gpu: &TxGpu,
    family: &str,
    payload_mode: bool,
    tx_relock: bool,
) {
    if family == "tu11x" {
        // TU11x standard flow: the FEAT block is not the unlock carrier (the
        // payload opens the four fuse-shadow PLM gates, the host stage keeps
        // them OPEN and applies volatile shadow overrides + a clean FLR).
        // Read the actual TU11x state instead of false-failing the tu10x
        // FEAT selector check.
        let gates = [
            gpu.pci.bar_read_u32(gpu.bar, tf::GATES[0].addr as u64),
            gpu.pci.bar_read_u32(gpu.bar, tf::GATES[1].addr as u64),
            gpu.pci.bar_read_u32(gpu.bar, tf::GATES[2].addr as u64),
            gpu.pci.bar_read_u32(gpu.bar, tf::GATES[3].addr as u64),
        ];
        let en_sw = gpu.pci.bar_read_u32(gpu.bar, tf::FUSE_EN_SW_OVERRIDE as u64);
        let g3 = gpu.pci.bar_read_u32(gpu.bar, tf::FUSE_OPT_DISABLE_GEN3_SPEED as u64);
        let g23 = gpu.pci.bar_read_u32(gpu.bar, tf::FUSE_OPT_PCIE_BOOT_GEN23_DIS as u64);
        let bg3 = gpu.pci.bar_read_u32(gpu.bar, tf::FUSE_OPT_PCIE_BOOT_GEN3_DIS as u64);
        let mut sm_or = 0u32;
        for index in 0..tf::FUSE_OPT_SM_SPEED_SELECT_COUNT as u32 {
            sm_or |= gpu.pci.bar_read_u32(
                gpu.bar,
                (tf::FUSE_OPT_SM_SPEED_SELECT_START + index * 4) as u64,
            );
        }
        let lcap = gpu.pci.bar_read_u32(gpu.bar, tf::XVE_LINK_CAP as u64);
        let lcap2 = gpu.pci.bar_read_u32(gpu.bar, tf::XVE_LINK_CAP2 as u64);
        let wpr_lo = gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::WPR2_LO as u64);
        let wpr_hi = gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::WPR2_HI as u64);
        let (can_a, can_b) = (
            gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::CANARY_A as u64),
            gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::CANARY_B as u64),
        );
        let can = crate::tx::canary_verdict(can_a, can_b);
        let gates_open = gates.iter().all(|&v| tf::gate_open(v));
        let intact = payload_mode
            && en_sw == 1
            && g3 == 0
            && g23 == 0
            && bg3 == 0
            && sm_or == 0
            && !tf::bad(lcap)
            && !tf::bad(lcap2)
            && (lcap & 0xf) >= 3
            && (lcap2 & 0x8) != 0;
        info!(
            "POST-GOP: TU11X-GEN3 gates=[{:#010x},{:#010x},{:#010x},{:#010x}] open={} (informational) en_sw={:#x} g3={:#x} g23={:#x} bg3={:#x} sm_speed_or={:#x} LCAP={:#010x} LCAP2={:#010x} WPR2={wpr_lo:#x}/{wpr_hi:#x} CANARY={can}({can_a:#010x}/{can_b:#010x}) (read-only, after the console rebuild)",
            gates[0], gates[1], gates[2], gates[3], gates_open, en_sw, g3, g23, bg3, sm_or, lcap, lcap2
        );
        if !payload_mode {
            info!("POST-GOP: TU11X replay mode - no fuse-shadow unlock expected");
        } else if intact {
            info!("POST-GOP: TU11X-GEN3 unlock intact after the console rebuild (shadows active, Gen3 capability present)");
        } else {
            info!(
                "POST-GOP: TU11X-GEN3 unlock NOT intact after the console rebuild - suspect the card's own GOP StartImage/devinit, not the Windows driver"
            );
        }
        let _ = tx_relock;
        return;
    }
    let (plm_at, ss0_at, ss1_at, readout_at) = if crate::tx::family_is_turing(family) {
        (TU10X_FEAT_PLM, TU10X_FEAT_SS0, TU10X_FEAT_SS1, TU10X_FEAT_READOUT)
    } else {
        (
            crate::tx::regs::FEAT_PLM,
            crate::tx::regs::FEAT_SS0,
            crate::tx::regs::FEAT_SS1,
            crate::tx::regs::FEAT_READOUT_1,
        )
    };
    let plm = gpu.pci.bar_read_u32(gpu.bar, plm_at as u64);
    let ss0 = gpu.pci.bar_read_u32(gpu.bar, ss0_at as u64);
    let ss1 = gpu.pci.bar_read_u32(gpu.bar, ss1_at as u64);
    let readout = gpu.pci.bar_read_u32(gpu.bar, readout_at as u64);
    let wpr_lo = gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::WPR2_LO as u64);
    let wpr_hi = gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::WPR2_HI as u64);
    // Reset canary (issues #164/#165): armed after the FLR, so "cleared"
    // here means the card's own ROM devinit ran a reset during the rebuild.
    let (can_a, can_b) = (
        gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::CANARY_A as u64),
        gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::CANARY_B as u64),
    );
    let can = crate::tx::canary_verdict(can_a, can_b);
    info!("POST-GOP: FEAT_PLM={plm:#x} SS0={ss0:#x} SS1={ss1:#x} READOUT_1={readout:#010x} WPR2_LO={wpr_lo:#010x} WPR2_HI={wpr_hi:#x} CANARY={can}({can_a:#010x}/{can_b:#010x}) (read-only, after the console rebuild)");
    if family == "ad102" {
        let xve_plm = gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::XVE_PLM as u64);
        let reconf_plm = gpu.pci.bar_read_u32(gpu.bar, crate::tx::regs::RECONFIG_PLM as u64);
        info!(
            "POST-GOP: Ada gates XVE_PLM={xve_plm:#010x} RECONFIG_PLM={reconf_plm:#010x} ({})",
            if xve_plm == 0xffff_ffff && reconf_plm == 0xffff_ffff {
                "gates intact after GOP reconnect"
            } else {
                "gates NOT intact - XVE_PLM/RECONFIG_PLM changed during GOP reconnect or driver init"
            }
        );
    }
    if !payload_mode {
        info!("POST-GOP: replay mode - the stock booter never opens the gate, so the booter status stays the verdict");
        return;
    }
    // The handoff end state depends on the relock marker, not the family:
    // the default everywhere is the gate held OPEN (the SS overrides are
    // the payload; Turing joined the GA10x/Ada open-gate shape after the
    // 2026-11-08 bench). \tx-relock.txt closes it again - proven end value
    // on Turing is 0xffffffef with the SS overrides still in place (see
    // the relock block in tx.rs); the GA10x/Ada relock shape has never
    // been benched, so there the raw readback is the record and a
    // mismatch is informational, not a verdict.
    let (want_plm, want_note) = if tx_relock {
        if crate::tx::family_is_turing(family) {
            (
                0xffff_ffef,
                "tu10x relock requested (\\tx-relock.txt): gate re-locked, SS values are the payload",
            )
        } else {
            (
                0xffff_ff8f,
                "ga10x/ada relock requested (\\tx-relock.txt) - shape never benched, readback is the record",
            )
        }
    } else {
        (0xffff_ffff, "gate handed off open (default since the 2026-11-08 bench)")
    };
    if plm == want_plm && ss0 == SS0_UNLOCK && ss1 == SS1_UNLOCK {
        info!("POST-GOP: unlock intact after the console rebuild (FEAT_PLM={plm:#x} = {want_note})");
    } else {
        info!(
            "POST-GOP: unlock NOT intact after the console rebuild (want plm={want_plm:#x} ss0={SS0_UNLOCK:#x} ss1={SS1_UNLOCK:#x}, got plm={plm:#x} ss0={ss0:#x} ss1={ss1:#x}) - suspect the card's own GOP StartImage/devinit (or the firmware), not the Windows driver"
        );
    }
}

/// Turing execution verdict. Chain-replay (stock booter): mailbox0 == 0
/// (kernel s_executeBooterUcode semantics) plus WPR2 still up - the stock
/// booter never touches the FEAT PLM, so demanding unlock values here would
/// fail a correct run. Payload mode (TU102 V67): the payload's two writes
/// are FEAT_PLM=0xffffffff + WPR2_HI=0 plus the ACR mutex-3 release - the
/// GA10x marker/WPRCFG triad does not exist on Turing; the factory
/// FEAT_READOUT_1 sample lands right after the PLM check, before any
/// selector write destroys the factory state.
/// Turing FEAT block addresses - NOT the GA10x/Ada 0x823xxx block! The
/// community-proven TU102 payload writes PLM at 0x409650 (cmp50hx lines
/// 294-296: PLM 0x409650 / SS0 0x409664 / SS1 0x40966c), and our M1 sweep
/// of 0x823800-0x82382f returning 13/13 badf5040 measured some OTHER
/// locked block. Attempts 11/12 most likely FIRED (WPR2_HI=0 is payload
/// write #2's target state) while we verified the wrong register.
pub const TU10X_FEAT_PLM: u32 = 0x0040_9650;
/// Turing `FEAT_OVR_QUADRO` (0x00409654; same field layout as Ampere/Ada
/// 0x00823808; host-write verified on TU106 `1f07`, issue #373).
pub const TU10X_FEAT_QUADRO: u32 = 0x0040_9654;
/// Turing `FECS_FEATURE_READOUT` (0x00409660; Quadro/ECC readout, same role
/// as Ampere/Ada 0x00823814). Distinct from the SS speed readout 0x409668.
pub const TU10X_FEAT_READOUT_0: u32 = 0x0040_9660;
pub const TU10X_FEAT_SS0: u32 = 0x0040_9664;
pub const TU10X_FEAT_SS1: u32 = 0x0040_966c;
/// Turing FEAT readout, same constant ssdiag carries (issue #42: the loader
/// previously logged the Ampere/Ada address here, which reads badf on Turing).
pub const TU10X_FEAT_READOUT: u32 = 0x0040_9668;

#[cfg(feature = "tx")]
pub fn verify_execution_tu10x(
    gpu: &TxGpu,
    family: &str,
    payload_mode: bool,
    meta: &[u8],
) -> Result<(), TxError> {
    let plm = gpu.pci.bar_read_u32(gpu.bar, TU10X_FEAT_PLM as u64);
    let ss0 = gpu.pci.bar_read_u32(gpu.bar, TU10X_FEAT_SS0 as u64);
    let ss1 = gpu.pci.bar_read_u32(gpu.bar, TU10X_FEAT_SS1 as u64);
    info!("POST-BOOT: FEAT_PLM={plm:#x} SS0={ss0:#x} SS1={ss1:#x} (Turing 0x4096xx block)");
    // Factory compute-throttle readout, from the Turing block itself (0x409668;
    // 0x823818 is the Ampere/Ada cluster and reads badf here - issue #42): on
    // Turing this is only readable once the payload has opened the FEAT PLM
    // (open-questions #1/#10). In replay mode it stays badf-locked and doubles
    // as the negative control.
    let readout1 = gpu.pci.bar_read_u32(gpu.bar, TU10X_FEAT_READOUT as u64);
    info!("POST-BOOT: FACTORY FEAT_READOUT_1={readout1:#010x} (0 = full speed; badf5040 = PLM still closed)");
    let mbox0 = gpu.pci.bar_read_u32(gpu.bar, (crate::tx::eng::SEC2 + 0x40) as u64);
    let wpr_hi = gpu.pci.bar_read_u32(gpu.bar, 0x001f_a828);
    info!("POST-BOOT: SEC2 MAILBOX0={mbox0:#010x} WPR2_HI={wpr_hi:#x}");
    // Success-path WITNESS (2026-12-02, rounds #7/#8 lesson): the GA/Ada
    // verify_execution path reads 0x1480-0x148c here, but this Turing
    // function never did - so the six-write stocktail chain's new terminal
    // (0x1CDD publishes mbox0=0, the 0x7C43..0x7D34 ladder halts) produced
    // no marker readback and both rounds were unjudgeable on silicon. The
    // halt path does not reach the BOOTER-FAIL-WITNESS in tx.rs (that one
    // lives on the fire-timeout unwind), so read the markers HERE, before
    // the verdict's failure FLR wipes the volatile scratch: planted
    // 0xC0DE00xx values = the walk reached that slot with the right
    // alignment; 0/badf = it never got there.
    let wit0 = gpu.pci.bar_read_u32(gpu.bar, 0x0000_1480);
    let wit1 = gpu.pci.bar_read_u32(gpu.bar, 0x0000_1484);
    let wit2 = gpu.pci.bar_read_u32(gpu.bar, 0x0000_1488);
    let wit3 = gpu.pci.bar_read_u32(gpu.bar, 0x0000_148c);
    info!("POST-BOOT: WITNESS-TU10X 0x1480={wit0:#010x} 0x1484={wit1:#010x} 0x1488={wit2:#010x} 0x148c={wit3:#010x} (pre-FLR; 0x1488/0x148c = the six-recipes-ctrl probe's A/V targets - planted 0xC0DE00xx values = the walk reached that slot with the right alignment)");
    if payload_mode && family == "tu11x" {
        // TU11x standard four-gate golden (56e5addb...): the payload's write
        // set is DEBUGCTRL_PLM / FLOORSWEEP_PLM / XVE_B_PLM / XP3G_PLM0.
        // The FEAT selectors are NOT part of this path (the host stage keeps
        // the four gates OPEN and drives the volatile fuse shadows + clean
        // post-Gen3 FLR).
        let gates = [
            gpu.pci.bar_read_u32(gpu.bar, tf::GATES[0].addr as u64),
            gpu.pci.bar_read_u32(gpu.bar, tf::GATES[1].addr as u64),
            gpu.pci.bar_read_u32(gpu.bar, tf::GATES[2].addr as u64),
            gpu.pci.bar_read_u32(gpu.bar, tf::GATES[3].addr as u64),
        ];
        info!(
            "POST-BOOT: TU11X-GEN3 four gates DEBUGCTRL_PLM={:#010x} FLOORSWEEP_PLM={:#010x} XVE_B_PLM={:#010x} XP3G_PLM0={:#010x}",
            gates[0], gates[1], gates[2], gates[3]
        );
        if gates.iter().all(|&v| tf::gate_open(v)) {
            info!("POST-BOOT: TU11X-GEN3 four-gate payload verified (all four PLM gates open)");
            return Ok(());
        }
        info!("POST-BOOT: TU11X-GEN3 four-gate payload did NOT land (one or more gates closed/poisoned)");
        wpr_desc_rejected_hint(mbox0, meta);
        return Err(TxError::EIO);
    }
    if !payload_mode {
        // Turing BOOT_DIRECT: mailbox0/1 keep the meta INPUT (the address we
        // passed), not a status - the sixth fire proved mbox0 == meta dev
        // address on a clean halt. Replay verdict = hard evidence only:
        // no SEC2 exception, WPR2 still up, PLM still locked; the boot-stage
        // scratch state is logged for the record.
        let exci = gpu.pci.bar_read_u32(gpu.bar, (crate::tx::eng::SEC2 + 0x0d0) as u64);
        let gsp_cpu = gpu.pci.bar_read_u32(gpu.bar, (crate::tx::eng::GSP + 0x100) as u64);
        let scratch14 = gpu.pci.bar_read_u32(gpu.bar, 0x0011_80f8);
        let bsi = gpu.pci.bar_read_u32(gpu.bar, 0x0011_80fc);
        info!(
            "POST-BOOT: SEC2 EXCI={exci:#010x} GSP_CPUCTL={gsp_cpu:#010x} SCRATCH14={scratch14:#010x} BSI15={bsi:#010x} (pre-chain BSI15=0x202001bf)"
        );
        if exci != 0 {
            info!("POST-BOOT: SEC2 exception during booter run - booter did not complete cleanly");
            return Err(TxError::EIO);
        }
        if wpr_hi >> 4 == 0 {
            info!("POST-BOOT: WPR2 down after stock boot");
            return Err(TxError::EIO);
        }
        info!("POST-BOOT: replay verdict ok (no exception, WPR2 up, PLM stays locked)");
        return Ok(());
    }
    // Extra PLM gates opened by the full-unlock payload (Gen3 + FLOORSWEEP
    // + PMGR display gates; host stage never closes them): read them back
    // so the loader.log carries the readback proof alongside the SS verdict.
    let debugctrl_plm = gpu.pci.bar_read_u32(gpu.bar, 0x0002_10e0);
    let xve_b_plm = gpu.pci.bar_read_u32(gpu.bar, 0x0008_8ab4);
    let xp3g_plm0 = gpu.pci.bar_read_u32(gpu.bar, 0x0008_e1b0);
    let floorsweep_plm = gpu.pci.bar_read_u32(gpu.bar, 0x0002_10dc);
    let pmgr_e5c8_plm = gpu.pci.bar_read_u32(gpu.bar, 0x0000_e5c4);
    let pmgr_e2b0_plm = gpu.pci.bar_read_u32(gpu.bar, 0x0000_e2b0);
    let pmgr_e2b4_plm = gpu.pci.bar_read_u32(gpu.bar, 0x0000_e2b4);
    info!(
        "POST-BOOT: EXTRA_PLM DEBUGCTRL_PLM={debugctrl_plm:#010x} XVE_B_PLM={xve_b_plm:#010x} XP3G_PLM0={xp3g_plm0:#010x} FLOORSWEEP_PLM={floorsweep_plm:#010x} PMGR_E5C8_PLM={pmgr_e5c8_plm:#010x} PMGR_E2B0_PLM={pmgr_e2b0_plm:#010x} PMGR_E2B4_PLM={pmgr_e2b4_plm:#010x} (readback after payload)"
    );
    // Verdict on the selectors, not on the PLM latch (issue #74, round 33).
    // TU102 `1e04` over TB4 completes the payload - SS0 reads 0x88888888 and
    // SS1 0x8 - while 0x409650 reads back 0xffffff8f, the same value tx.rs
    // calls "the surprise" at handoff. Gating on PLM there is a guaranteed
    // false negative, and because the failure path restores the stock
    // signature, a successful payload ends the boot locked instead of
    // unlocked. ssdiag verdicts on SS0/SS1 for exactly this reason; do the
    // same here and keep PLM logged as the write gate it is.
    //
    // TWO proven success shapes (2026-11-08 bench, Z370/TU106 vs #74's
    // TU102-over-TB4): (A) the payload writes the selectors itself and the
    // PLM latch reads back LOCKED - this gate was built for that shape;
    // (B) the payload opens ONLY the PLM and the loader writes the
    // selectors as host right after (the v2.1.10 flow, every TU106/Z370
    // success log: "selector write: SS0=0x88888888"). Shape B was locked
    // out when the verdict started requiring payload-written SS - the
    // bench run failed EIO with PLM=0xffffffff open and SS at factory,
    // exactly the shape v2.1.10 unlocks. With the PLM open, the host
    // selector writes land and their READBACK is the verdict - report Ok
    // and let tx.rs's write_selector path decide.
    if ss0 != SS0_UNLOCK || ss1 != SS1_UNLOCK {
        if plm == 0xffff_ffff {
            info!(
                "POST-BOOT: PLM open, payload did not write the selectors (ss0={ss0:#x} ss1={ss1:#x} factory) - shape B: the loader writes them next, readback decides"
            );
            return Ok(());
        }
        info!(
            "POST-BOOT: tu10x selectors not written (ss0={ss0:#x} want {SS0_UNLOCK:#x}, ss1={ss1:#x} want {SS1_UNLOCK:#x}) and PLM still locked - the payload's writes did not happen"
        );
        wpr_desc_rejected_hint(mbox0, meta);
        return Err(TxError::EIO);
    }
    if plm != 0xffff_ffff {
        info!(
            "POST-BOOT: PLM={plm:#x} did not read back open, but the selectors are written - PLM is the write gate, not the verdict (issue #74)"
        );
    }
    Ok(())
}

/// FLR phase (unlock_610.c unlock_transaction_reset, EFI adaptation):
/// pre-FLR selector verify -> BME clear -> config-space FLR trigger ->
/// post-FLR GFW/WPR2/selector survival. PCI config via PciIo.
#[cfg(feature = "tx")]
pub fn flr_phase(gpu: &TxGpu, family: &str, payload_mode: bool) -> Result<(), TxError> {
    flr_phase_with_ecc(gpu, family, payload_mode, None).map(|_| ())
}

/// FLR phase with optional pre-DevInit Ampere/Ada ECC override arming (written
/// after PCI state restore and before GFW DevInit programs `LMR`/`FBHUB`, then
/// verified post-GFW). Returns `true` iff the ECC override was armed and
/// verified intact after GFW halt.
#[cfg(feature = "tx")]
pub fn flr_phase_with_ecc(
    gpu: &TxGpu,
    family: &str,
    payload_mode: bool,
    ecc_mode: Option<txini::EccMode>,
) -> Result<bool, TxError> {
    // FEAT SS0/SS1 addresses are family-specific (Turing 0x409664/6c vs
    // GA10x/Ada 0x82381c/20) and PLM-locked at PL0 until a payload opens
    // the FEAT PLM - in replay the read failing is expected, not an error.
    let (ss0_at, ss1_at) = if crate::tx::family_is_turing(family) {
        (TU10X_FEAT_SS0, TU10X_FEAT_SS1)
    } else {
        (crate::tx::regs::FEAT_SS0, crate::tx::regs::FEAT_SS1)
    };
    let ss0 = gpu.read32(ss0_at).unwrap_or(0);
    let ss1 = gpu.read32(ss1_at).unwrap_or(0);
    info!("pre-FLR selectors: ss0={ss0:#x} ss1={ss1:#x} (0 = locked, expected in replay)");
    if payload_mode && (ss0 != SS0_UNLOCK || ss1 != SS1_UNLOCK) {
        return Err(TxError::EIO);
    }
    // FLR is only defined in D0 (PCIe); on a resume entry the function may
    // still sit in D3hot where the previous session parked it.
    let pm = crate::tx::pm_flr_pre(gpu.pci);
    // pci_save_state analog: FLR resets the BARs to 0 - without restoring
    // them the post-FLR BAR polls read 0xffffffff (first flr_phase entry
    // ever failed exactly there, 2026-10-26).
    let mut saved = [0u32; 10]; // 0x04 command, 0x08..0x0c, 0x10..0x24 BARs
    for (i, slot) in saved.iter_mut().enumerate() {
        *slot = gpu.pci.config_read_u32(0x04 + i as u32 * 4);
    }
    // BME clear (PCI command bit 2), then FLR (Device Control bit 15) -
    // TOTORONG craft: preserve the rest of Device Control (our old write
    // of 0x8000 clobbered MPS/MRR), wait Transactions Pending first, and
    // keep 100 ms of total silence after the FLR write (PCI spec).
    gpu.pci.cfg_write_u16(4, 0x0007 & !0x0004); // MMIO+port IO on, BME off
    let cmd = gpu.pci.config_read_u16(0x04);
    if cmd & 0x0004 != 0 {
        info!("FLR: BME stuck");
        return Err(TxError::EIO);
    }
    let id_before = gpu.pci.config_read_u32(0x00);
    if id_before == 0xffff_ffff || id_before == 0 || id_before & 0xffff != 0x10de {
        info!("FLR: GPU identity unreadable before reset ({id_before:#010x})");
        return Err(TxError::EIO);
    }
    // PCIe capability by walk (Device Control at +0x08), not by the measured
    // 0x78 constant: a wrong offset would write the FLR bit into an unrelated
    // dword and the reset would silently never happen.
    let pcie = match crate::pci::flr_pcie_cap(gpu.pci) {
        Ok(p) => p,
        Err(why) => {
            info!("FLR: REFUSED - {why} (no blind 0x78 fallback)");
            return Err(TxError::EIO);
        }
    };
    let devctl = gpu.pci.config_read_u16(pcie as u32 + 0x08);
    let mut pending_clear = false;
    for _ in 0..1000 {
        let devsta = gpu.pci.config_read_u16(pcie as u32 + 0x0a);
        if devsta != 0xffff && devsta & 0x20 == 0 {
            pending_clear = true;
            break;
        }
        uefi::boot::stall(core::time::Duration::from_millis(1));
    }
    if !pending_clear {
        info!("FLR: transactions-pending did not clear - reset NOT issued");
        return Err(TxError::EIO);
    }
    // FLR bit 15 of Device Control at the walked offset.
    gpu.pci.cfg_write_u16(pcie as u32 + 0x08, devctl | 0x8000);
    info!("PCIe FLR triggered");
    uefi::boot::stall(core::time::Duration::from_millis(100)); // no access of any kind to the function
    gpu.pci.cfg_write_u16(pcie as u32 + 0x08, devctl);
    // Wait for config to answer before any BAR access (TOTORONG GuFlr tail).
    let mut id_after = 0u32;
    for _ in 0..1000 {
        id_after = gpu.pci.config_read_u32(0x00);
        if id_after == id_before {
            break;
        }
        uefi::boot::stall(core::time::Duration::from_millis(1));
    }
    // pci_restore_state analog: decode off, high BAR dwords first, command
    // (never BME) last - then the post-FLR BAR polls work.
    gpu.pci.cfg_write_u16(4, 0x0000);
    for i in (2..10).rev() {
        gpu.pci.cfg_write_u32(0x04 + i as u32 * 4, saved[i]);
    }
    gpu.pci.cfg_write_u16(4, (saved[0] as u16) & !0x0004);
    let cmd_rb = gpu.pci.config_read_u16(0x04);
    let expected_cmd = (saved[0] as u16) & !0x0004;
    if id_after != id_before {
        info!("FLR: post-reset identity {id_after:#010x} != pre-reset {id_before:#010x}");
        return Err(TxError::EIO);
    }
    let devctl_rb = gpu.pci.config_read_u16(pcie as u32 + 0x08);
    if devctl_rb & 0x8000 != 0 {
        info!("FLR: DevCtl FLR bit remained set after reset ({devctl_rb:#06x})");
        return Err(TxError::EIO);
    }
    if cmd_rb != expected_cmd {
        info!("FLR: command restore mismatch (got {cmd_rb:#06x}, expected {expected_cmd:#06x})");
        return Err(TxError::EIO);
    }
    for i in 3..9 {
        let off = 0x04 + i as u32 * 4;
        let rb = gpu.pci.config_read_u32(off);
        if rb != saved[i] {
            info!("FLR: config restore mismatch at {off:#04x}: {rb:#010x} != saved {:#010x}", saved[i]);
            return Err(TxError::EIO);
        }
    }
    info!("FLR: pci state restored and readback verified (cmd={cmd_rb:#06x})");
    // Optional Ampere/Ada ECC override MUST be written here, before GFW DevInit
    // programs LOCAL_MEMORY_RANGE (0x100ce0) and FBHUB (0x100b18) around
    // GFW_BOOT=0x303; writing `full` post-GFW mismatches LMR vs FBPA_CS.
    let ecc_armed = if payload_mode && !crate::tx::family_is_turing(family) {
        ecc_mode.and_then(|mode| crate::tx::apply_ecc_override_pre_gfw(gpu, mode))
    } else {
        None
    };
    // Post-FLR: the chip reboots itself; GFW_BOOT cycles through states and
    // the cores settle into HALT afterwards (observed: CPUCTL 0x0 while
    // rebooting - the immediate HALT check fired too early). Poll HALT
    // generously; a timeout is logged but NOT fatal - the FLR itself is the
    // hardware guarantee that our states are wiped.
    let _ = gpu.poll_us(crate::tx::regs::GFW_BOOT, 0xff, 0xff, 5_000_000, false);
    match gpu.poll_us(crate::tx::regs::GFW_CPUCTL, 0x10, 0x10, 10_000_000, false) {
        Ok(()) => info!("POST-FLR: GFW halted the cores"),
        Err(_) => {
            let cpuctl = gpu.read32(crate::tx::regs::GFW_CPUCTL).unwrap_or(0);
            info!("POST-FLR: GSP HALT not observed within 10s (cpuctl={cpuctl:#x}) - continuing (FLR is the state guarantee)");
        }
    }
    let (lo, hi) = match (
        gpu.pci.bar_try_read_u32(gpu.bar, 0x001f_a824 as u64),
        gpu.pci.bar_try_read_u32(gpu.bar, 0x001f_a828 as u64),
    ) {
        (Some(lo), Some(hi)) => (lo, hi),
        _ => {
            info!("POST-FLR: WPR2 readback failed (BAR0 unreadable)");
            return Err(TxError::EIO);
        }
    };
    info!("POST-FLR: WPR2={lo:#x}/{hi:#x}");
    if hi >> 4 != 0 {
        info!("POST-FLR: WPR2_HI={hi:#010x} not cleared by the reset");
        return Err(TxError::EIO);
    }
    let ss0 = gpu.read32(ss0_at).unwrap_or(0);
    let ss1 = gpu.read32(ss1_at).unwrap_or(0);
    info!("POST-FLR selectors: ss0={ss0:#x} ss1={ss1:#x} (0 = locked, expected in replay)");
    if payload_mode && (ss0 != SS0_UNLOCK || ss1 != SS1_UNLOCK) {
        return Err(TxError::EIO); // AON survival violated
    }
    crate::tx::pm_flr_post(gpu.pci, pm);
    let ecc_applied = ecc_armed
        .as_ref()
        .is_some_and(|armed| crate::tx::verify_ecc_override_post_gfw(gpu, armed));
    Ok(ecc_applied)
}
