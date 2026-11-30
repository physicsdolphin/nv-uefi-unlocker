//! Pre-confirm environment preflight (borrowed UX from universal-gpu-unlock's
//! live menu checks): lines the operator can act on before the confirm window
//! commits.
//!
//! - CSM: EFI_LEGACY_BIOS_PROTOCOL presence. The CSM thunk module
//!   (LegacyBiosDxe / CsmThunk) installs this protocol when BIOS CSM is
//!   enabled; absence = pure UEFI boot. GUID db9a1e3d-45cb-4abb-853b-e5387fdb
//!   2e2d (IntelFrameworkPkg LegacyBios.h; also indexed by qiling/uefireverse
//!   GUID databases). LocateProtocol is a pure boot-services call — zero
//!   hardware touch, so the line is safe before consent. We deliberately do
//!   NOT replicate upstream's "CSM video active" heuristics: those read PciIo
//!   attributes and open-protocol agents, i.e. protocol touches we keep
//!   behind the confirm window. Detection limitation, stated on the line:
//!   presence means the CSM module is installed, not that legacy video
//!   currently owns the console.
//! - ReBAR verdict: one line after enumeration. Field FAQ (ReBarUEFI-era
//!   confusion): users assume ReBAR is a prerequisite — it is tuning only,
//!   the compute unlock runs on BAR0 alone.

use core::ptr::null_mut;
use log::info;
use uefi::{guid};

const LEGACY_BIOS_GUID: uefi::Guid = guid!("db9a1e3d-45cb-4abb-853b-e5387fdb2e2d");

/// CSM state line — call before the confirm window (pure UEFI service call).
pub fn csm_line() {
    let Some(st) = uefi::table::system_table_raw() else { return };
    // Safety: boot services are live; LocateProtocol is read-only for us.
    let present = unsafe {
        let bt = st.as_ref().boot_services;
        if bt.is_null() {
            false
        } else {
            let mut proto: *mut core::ffi::c_void = null_mut();
            ((*bt).locate_protocol)(
                &LEGACY_BIOS_GUID,
                null_mut(),
                (&mut proto as *mut *mut core::ffi::c_void).cast(),
            ) == uefi::Status::SUCCESS
                && !proto.is_null()
        }
    };
    if present {
        info!(
            "PREFLIGHT: CSM PRESENT (EFI_LEGACY_BIOS_PROTOCOL installed - legacy OpROMs may own the console; CSM failure shapes: docs/csm-compat.md)"
        );
    } else {
        info!("PREFLIGHT: CSM not detected (pure UEFI boot)");
    }
}

/// ReBAR verdict — call once after enumeration (the per-GPU config-space walk
/// in `describe_nvidia` prints the cap details before this line).
pub fn rebar_note(gpus_present: bool) {
    if !gpus_present {
        return;
    }
    info!(
        "PREFLIGHT: ReBAR is optional tuning - the unlock does not require it (per-GPU cap details above)"
    );
}
