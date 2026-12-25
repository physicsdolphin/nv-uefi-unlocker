//! CMP 40HX (`10de:1f0b`, TU106) OS-side PCIe Gen3 activation for ssdiag.
//!
//! The volatile fuse-shadow unlock is the pre-driver EFI stage's job; ssdiag
//! is an in-OS user-mode tool and deliberately performs **no BAR0 / fuse
//! writes** and loads **no pmxdrv/third-party driver** on this path. On a
//! normal Windows boot without the EFI cmp_gen3 stage the PLM gates are closed
//! and fuse-shadow is not reachable from user mode; with nvlddmkm active the
//! driver has already consumed boot-time fuse state. What genuinely works
//! after the EFI stage is OS-side activation:
//!
//!   1. strict `10de:1f0b` PnP identity gate (other cards refused, zero writes);
//!   2. write + read-back `RMPcieLinkSpeed=0x5` on the adapter's validated
//!      Control\Class key (MatchingDeviceId must name the target device);
//!   3. issue `NV2080_CTRL_CMD_BUS_SET_PCIE_SPEED` (`0x20801805`) speed 2 then
//!      3 through the loaded `nvlddmkm.sys` RM escapes (`\\.\NvAdminDevice`
//!      with `D3DKMTEscape` fallback, implemented in `rm_pcie.rs`), matching
//!      the card through RM IDs and retrying transient RM statuses; the
//!      verdict is the post-switch link speed/width read-back.
//!
//! The command is Administrator-only (registry write + RM access), never
//! touches the ESP, scheduled tasks, services, or any third-party driver, and
//! reports the remaining boot-time condition: the EFI cmp_gen3 fuse-shadow
//! state is volatile per boot and must be re-applied by the pre-driver stage
//! each boot. BAR0/PLM gate read-back is intentionally skipped because this
//! path does not load pmxdrv; the user-mode verdict is the RM link read-back.

use super::*;
use std::time::Duration;

pub const CMP40HX_DEVICE_ID: u16 = 0x1f0b;
pub const RMPCIE_LINK_SPEED_NAME: &str = "RMPcieLinkSpeed";
/// NVIDIA RM policy DWORD: bits 1:0 = Gen2 allowed, bits 3:2 = Gen3 allowed.
pub const RMPCIE_LINK_SPEED_GEN3: u32 = 0x5;

/// Strict PnP instance identity: both the vendor tag and the extracted device
/// ID must be the CMP 40HX (`10de:1f0b`). No other device is admitted.
pub fn pnp_instance_is_cmp40hx(instance: &str) -> bool {
    instance.to_uppercase().contains("VEN_10DE")
        && dev_id_from(instance) == Some(CMP40HX_DEVICE_ID)
}

/// Device-ID check on a class key's MatchingDeviceId (uppercase contains
/// `VEN_10DE&DEV_xxxx`, the same identity check upstream cmp unlocker uses).
pub fn matching_device_id_matches(matching: &str, device_id: u16) -> bool {
    matching
        .to_uppercase()
        .contains(&format!("VEN_10DE&DEV_{device_id:04X}"))
}

#[derive(Clone, Debug)]
pub enum RegistryOutcome {
    AlreadySet { key: String },
    Written { key: String, old: Option<u32> },
}

/// Write `RMPcieLinkSpeed=0x5` to the adapter's validated class key with
/// read-back verification. Refuses a stale/card-swap key whose
/// MatchingDeviceId does not name the target device.
pub fn ensure_rmpcie_link_speed(
    instance: &str,
    devinst: u32,
    device_id: u16,
) -> Result<RegistryOutcome, String> {
    let key = driver_class_key(instance, devinst).ok_or_else(|| {
        format!(
            "no NVIDIA Control\\Class driver key resolved for {instance} (driver not installed or never bound this boot?)"
        )
    })?;
    let matching = hklm_string(&key, "MatchingDeviceId").ok_or_else(|| {
        format!("class key {key} has no readable MatchingDeviceId; refusing registry write")
    })?;
    if !matching_device_id_matches(&matching, device_id) {
        return Err(format!(
            "class key {key} MatchingDeviceId={matching:?} does not match VEN_10DE&DEV_{device_id:04X}; refusing registry write"
        ));
    }
    let old = hklm_dword(&key, RMPCIE_LINK_SPEED_NAME);
    if old == Some(RMPCIE_LINK_SPEED_GEN3) {
        return Ok(RegistryOutcome::AlreadySet { key });
    }
    hklm_set_dword_verified(&key, RMPCIE_LINK_SPEED_NAME, RMPCIE_LINK_SPEED_GEN3)?;
    Ok(RegistryOutcome::Written { key, old })
}

fn is_admin() -> bool {
    let mgr = unsafe {
        win::OpenSCManagerW(
            core::ptr::null(),
            core::ptr::null(),
            SC_MANAGER_CREATE_SERVICE,
        )
    };
    if mgr.is_null() {
        false
    } else {
        unsafe {
            win::CloseServiceHandle(mgr);
        }
        true
    }
}

fn print_rm_summary(summary: &rm_pcie::TrainSummary) {
    for note in &summary.notes {
        println!("{} RM {note}", tag("CMP40HX-GEN3:"));
    }
    for report in &summary.reports {
        println!(
            "{} RM report {} gpu_id=0x{:x} {} before cur=Gen{} x{} max=Gen{} x{} ({}) -> after cur=Gen{} x{} max=Gen{} x{} already_gen3={}",
            tag("CMP40HX-GEN3:"),
            report.transport,
            report.gpu_id,
            report.bdf_string(),
            report.before.cur_speed,
            report.before.cur_width,
            report.before.max_speed,
            report.before.max_width,
            report.before.gen_info_string(),
            report.after.cur_speed,
            report.after.cur_width,
            report.after.max_speed,
            report.after.max_width,
            report.already_gen3
        );
    }
    for error in &summary.transport_errors {
        println!(
            "{} RM TRANSPORT-ERROR {error}",
            tag("CMP40HX-GEN3:")
        );
    }
    if let Some(error) = &summary.error {
        println!(
            "{} RM {} - {error}",
            tag("CMP40HX-GEN3:"),
            red("FAILED")
        );
    } else if summary.ok() {
        println!(
            "{} RM {} - Gen3 link confirmed by post-switch RM read-back",
            tag("CMP40HX-GEN3:"),
            green("OK")
        );
    } else {
        println!(
            "{} RM {} - no verified Gen3 read-back",
            tag("CMP40HX-GEN3:"),
            red("FAILED")
        );
    }
}

/// Standalone `--cmp40hx-gen3` entry point. Runs before the pmxdrv/probe
/// path, so this mode never maps BAR0 and never loads the embedded driver.
/// Exit codes: 0 all verified, 1 registry/RM incomplete, 2 identity/admin/usage
/// refusal (zero writes).
pub fn run_standalone(select: Option<&str>) -> i32 {
    let (gpus, skipped) = match discover_gpus() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("{error}");
            return 2;
        }
    };
    if gpus.is_empty() {
        eprintln!("CMP40HX-GEN3: REFUSED - no NVIDIA display adapter found; zero writes");
        for line in &skipped {
            eprintln!("  skipped {line}");
        }
        return 2;
    }
    let mut selected: Vec<Gpu> = gpus;
    if let Some(filter) = select {
        let upper = filter.to_uppercase();
        selected.retain(|gpu| gpu.id.to_uppercase().contains(&upper));
        if selected.is_empty() {
            eprintln!("--select {filter:?}: no NVIDIA function matches");
            return 2;
        }
    }

    let mut targets: Vec<Gpu> = Vec::new();
    for gpu in selected {
        if pnp_instance_is_cmp40hx(&gpu.id) {
            targets.push(gpu);
        } else {
            println!(
                "{} REFUSED - {} is not the CMP 40HX (10de:1f0b); zero writes",
                tag("CMP40HX-GEN3:"),
                gpu.id
            );
        }
    }
    if targets.is_empty() {
        eprintln!(
            "CMP40HX-GEN3: REFUSED - no selected NVIDIA function is the CMP 40HX (10de:1f0b); zero writes"
        );
        return 2;
    }

    if !is_admin() {
        eprintln!(
            "CMP40HX-GEN3: REFUSED - Administrator required for the RMPcieLinkSpeed registry write and RM speed request; zero writes"
        );
        return 2;
    }

    println!(
        "{} BEGIN CMP 40HX (10de:1f0b) OS-side PCIe Gen3 activation - {}: no BAR0/fuse writes, no pmxdrv, no third-party driver, no scheduled tasks, no ESP edits; requires the pre-driver EFI cmp_gen3 stage to have applied the volatile fuse-shadow unlock this boot",
        tag("CMP40HX-GEN3:"),
        green("user-mode")
    );
    println!(
        "{} NOTE BAR0/PLM gate read-back is skipped here (this path loads no pmxdrv and performs zero BAR0 writes); the user-mode verdict is the RM link read-back below",
        tag("CMP40HX-GEN3:")
    );

    let mut rc = 0;
    for gpu in &targets {
        println!(
            "{} TARGET {} bdf={:?} (verified CMP 40HX identity)",
            tag("CMP40HX-GEN3:"),
            gpu.id,
            gpu.bdf
        );
    }

    // (3) Registry policy: RMPcieLinkSpeed=0x5 with read-back verification.
    let mut registry_written = false;
    for gpu in &targets {
        match ensure_rmpcie_link_speed(&gpu.id, gpu.devinst, CMP40HX_DEVICE_ID) {
            Ok(RegistryOutcome::AlreadySet { key }) => println!(
                "{} REGISTRY RMPcieLinkSpeed=0x5 already present and read back on {key}",
                tag("CMP40HX-GEN3:")
            ),
            Ok(RegistryOutcome::Written { key, old }) => {
                registry_written = true;
                println!(
                    "{} REGISTRY RMPcieLinkSpeed=0x5 written and read back on {key} (previous: {})",
                    tag("CMP40HX-GEN3:"),
                    old.map(|value| format!("{value:#x}"))
                        .unwrap_or_else(|| "absent".into())
                );
            }
            Err(error) => {
                println!(
                    "{} REGISTRY {} - {error}",
                    tag("CMP40HX-GEN3:"),
                    red("FAILED")
                );
                rc = 1;
            }
        }
    }
    if registry_written {
        println!(
            "{} NOTE RMPcieLinkSpeed is load-time driver policy: the just-written value only takes effect after nvlddmkm reloads (reboot, optionally through the EFI cmp_gen3 stage); this same-boot RM request can return 0x56 NV_ERR_NOT_SUPPORTED until then",
            tag("CMP40HX-GEN3:")
        );
    }

    // (4) RM speed request (2 -> 3) via NvAdminDevice / D3DKMTEscape.
    let target_bdf = if targets.len() == 1 {
        targets[0].bdf.map(|(bus, dev, _func)| (bus, dev))
    } else {
        None
    };
    let opts = rm_pcie::TrainOptions::default();
    let mut sleep_ms = |ms: u32| {
        if ms > 0 {
            std::thread::sleep(Duration::from_millis(u64::from(ms)));
        }
    };
    let summary = rm_pcie::train_pcie_gen3(target_bdf, &opts, &mut sleep_ms);
    print_rm_summary(&summary);
    if !summary.ok() {
        rc = 1;
    }

    println!(
        "{} NOTE the EFI cmp_gen3 fuse-shadow unlock is volatile per boot and this command performed no BAR0/fuse writes; rerun the pre-driver EFI cmp_gen3 stage every boot",
        tag("CMP40HX-GEN3:")
    );
    rc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_gate_is_strictly_10de_1f0b() {
        assert!(pnp_instance_is_cmp40hx(
            r"PCI\VEN_10DE&DEV_1F0B&SUBSYS_00000000&REV_A1"
        ));
        assert!(pnp_instance_is_cmp40hx("pci\\ven_10de&dev_1f0b"));
        assert!(!pnp_instance_is_cmp40hx(
            r"PCI\VEN_10DE&DEV_1F07&SUBSYS_00000000"
        ));
        assert!(!pnp_instance_is_cmp40hx(
            r"PCI\VEN_10DE&DEV_1F06&SUBSYS_00000000"
        ));
        assert!(!pnp_instance_is_cmp40hx(
            r"PCI\VEN_10DE&DEV_2189&SUBSYS_00000000"
        ));
        assert!(!pnp_instance_is_cmp40hx(r"PCI\VEN_1002&DEV_1F0B"));
        assert!(!pnp_instance_is_cmp40hx("PCI\\VEN_10DE&DEV_1F0"));
        assert!(!pnp_instance_is_cmp40hx(""));
    }

    #[test]
    fn matching_device_id_check_is_device_specific() {
        assert!(matching_device_id_matches(
            r"PCI\VEN_10DE&DEV_1F0B&SUBSYS_00000000",
            CMP40HX_DEVICE_ID
        ));
        assert!(matching_device_id_matches(
            "ven_10de&dev_1f0b",
            CMP40HX_DEVICE_ID
        ));
        assert!(!matching_device_id_matches(
            r"PCI\VEN_10DE&DEV_1F07&SUBSYS_00000000",
            CMP40HX_DEVICE_ID
        ));
        assert!(!matching_device_id_matches("", CMP40HX_DEVICE_ID));
        assert_eq!(RMPCIE_LINK_SPEED_GEN3, 0x5);
        assert_eq!(rm_pcie::CMD_BUS_SET_PCIE_SPEED, 0x2080_1805);
    }
}
