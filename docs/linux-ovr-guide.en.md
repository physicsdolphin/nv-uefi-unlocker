# Linux OVR Unlock Guide for AD107 (RTX 4050 Laptop) and AD10x

[中文](linux-ovr-guide.md) · [FAQ Linux OVR procedure](faq.en.md#ovr-linux)

> **Status**: Verified on RTX 4050 Laptop (10de:28a1, AD107) — Ubuntu 26.04, kernel 7.0, driver 620.85.02  
> **Issue**: [#555](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/555) | **PR**: [#556](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/556)
>
> **Read this first**: since PR #556 landed, `--ovr-race` **is** the complete Linux OVR transaction — it stops GPU services/containers and `/dev/nvidia*` holders, unloads the modules, performs the SBR, fixes PCI CMD, runs the timed sandwich, reloads the stack and verifies `VERDICT: UNLOCKED` + CUDA SM + NVML cores + Xid in one command (details in the [FAQ](faq.en.md#ovr-linux)):
>
> ```bash
> sudo python3 tools/diag-unlock.py --bdf 0000:01:00.0 --ovr-race --sync-wpr
> ```
>
> The manual steps below document the procedure **as it was performed and verified in #555** — kept for understanding, troubleshooting, and hosts where the automated path is unavailable. For the SBR-vs-FLR mechanism see [Linux OVR hot reload: mechanism and #555 field evidence](linux-ovr-hot-reload.en.md).

---

## Prerequisites

| Component | Requirement |
|-----------|-------------|
| **GPU** | AD107 mobile (RTX 4050/4060 Laptop) or AD10x desktop with TPC headroom |
| **Tool** | nv-uefi-unlocker v2.3.0-rc7+ |
| **OS** | Linux (tested Ubuntu 26.04, kernel 7.0+) |
| **Driver** | NVIDIA 620.85.02+ (560+ series) |
| **Kernel config** | `CONFIG_STRICT_DEVMEM=n` or boot with `iomem=relaxed` |
| **Secure Boot** | **Disabled** (required for UEFI loader execution) |

---

## Hardware Topology Check

Before starting, confirm your GPU has unlockable TPCs:

```bash
# Install diag-unlock.py dependencies
pip3 install pynvml python-nvml  # or use system packages

# Run inventory
python3 tools/diag-unlock.py --inventory
```

**Expected output for RTX 4050 Laptop (10de:28a1)**:
```
GPU: 10de:28a1 (AD107)
TPC: 10/12 active (20/24 SM)
OPT_TPC_DEFECTIVE: 1
Theoretical max: 11/12 TPC = 22 SM = 2816 CUDA cores
```

If `OPT_TPC_DEFECTIVE=0` and all TPCs active → **no unlock possible**.

---

## Step 1: Build USB Boot Stick

```bash
# On build machine (Linux/macOS/Windows)
rustup target add x86_64-unknown-uefi
cargo efi-tx  # Release build with TX (write) feature

# Create USB root (adjust Family for your GPU: 40=Ada, 30=Ampere, 20=Turing, 16=GTX 16)
./release/make-usbroot.sh -Family 40 \
  -AssetsExe ./target/release/assets.exe \
  -BootEfi ./target/x86_64-unknown-uefi/release/loader.efi

# Copy ./usbroot/ to FAT32 USB stick
```

---

## Step 2: Boot from USB & Run Loader

1. Boot target machine from USB (UEFI mode, Secure Boot **OFF**)
2. Loader executes automatically — wait for completion
3. **Verify read-backs** (not just "FINISH"):
   - `FEAT_PLM = 0xffffffff`
   - `SS0 = 0x88888888`
   - `SS1 = 0x8`
4. Loader chain-loads Windows/Linux bootloader

---

## Step 3: Linux Post-Boot Unlock Procedure

### 3.1 Prepare Environment

```bash
# Disable services that interfere
sudo systemctl disable --now nvidia-cdi-refresh.service
sudo systemctl disable --now nvidia-powerd.service 2>/dev/null || true
sudo systemctl disable --now nvidia-persistenced.service 2>/dev/null || true

# Stop display manager
sudo systemctl stop display-manager  # or gdm3, sddm, lightdm

# Kill all GPU processes
sudo fuser -k /dev/nvidia* 2>/dev/null || true
sudo fuser -k /dev/dri/card* 2>/dev/null || true
```

### 3.2 Unload NVIDIA Modules

```bash
# Snapshot current modules (for restore)
lsmod | grep -E '^nvidia' > /tmp/nvidia_modules_before.txt

# Unload in reverse dependency order
sudo modprobe -r nvidia_uvm nvidia_drm nvidia_modeset nvidia 2>/dev/null || true

# Verify unloaded
lsmod | grep nvidia  # Should be empty
```

### 3.3 Secondary Bus Reset (SBR) — CRITICAL

**FLR does NOT work**. Only SBR triggers full GSP reset. Must be done while the `nvidia` modules are unloaded; the AON unlock state survives the reset (`FEAT_PLM`/`SS0`/`SS1`/`RECONFIG_PLM` stay open, diag still reports `VERDICT: UNLOCKED`).

```bash
# The GPU function itself (adjust the BDF to your card)
GPU_PCI="0000:01:00.0"

# Set the endpoint's reset method to bus (SBR)
echo bus | sudo tee /sys/bus/pci/devices/$GPU_PCI/reset_method

# Trigger SBR through the endpoint's own reset file
echo 1 | sudo tee /sys/bus/pci/devices/$GPU_PCI/reset

# Restore the original reset method
echo default | sudo tee /sys/bus/pci/devices/$GPU_PCI/reset_method

# Wait for the device to come back
sleep 3
```

### 3.4 Restore PCI CMD Register

After SBR + module unload, BAR0 reads all 1s. Restore MEM+BME+I/O:

```bash
# 0x0007 = MEM (bit 1) + BME (bit 2) + I/O (bit 0)
sudo setpci -s 01:00.0 04.w=0007

# Verify
sudo setpci -s 01:00.0 04.w  # Should show 0007
```

### 3.5 Clear Residual OVR

```bash
# Read all 12 GPC_OVR slots first (g=0..11; address = 0x820a40 + 4*g)
sudo python3 tools/diag-unlock.py --bdf 0000:01:00.0 --read-offset 0x820a40-0x820a6c

# Clear every slot that reads non-zero (example clears GPC0)
sudo python3 tools/diag-unlock.py --bdf 0000:01:00.0 --target-offset 0x820a40 --value 0
```

### 3.6 OVR Race + Driver Reload

```bash
# Run the OVR race with WPR sync and PM disabled
sudo python3 tools/diag-unlock.py \
  --bdf 0000:01:00.0 \
  --ovr-race \
  --sync-wpr \
  --sync-timeout-ms 20000 \
  --trigger-cmd 'modprobe -C /dev/null nvidia NVreg_DynamicPowerManagement=0x00'
# (-C /dev/null bypasses blacklist/alias-off hosts; drop it if modprobe resolves normally)
```

**Expected output**: Race succeeds, driver loads, topology shows 22 SM.

### 3.7 Verify Unlock

```bash
# Multiple verification methods
nvidia-smi --query-gpu=multiprocessor_count --format=csv,noheader
# Should output: 22

python3 -c "import torch; print(torch.cuda.get_device_properties(0).multi_processor_count)"
# Should output: 22

# Live TPC/SM topology scan (prints the VERDICT line; the current
# --ovr-race performs this verification automatically at the end)
sudo python3 tools/diag-unlock.py --bdf 0000:01:00.0 --read-offset 0x820760-0x820780
```

---

## Step 4: Persist Settings Across Reboot

### 4.1 Disable RTD3 Power Management

```bash
# Create modprobe rule
echo 'options nvidia NVreg_DynamicPowerManagement=0' | sudo tee /etc/modprobe.d/nvidia-pm.conf

# Update initramfs
sudo update-initramfs -u

# Force GPU power on at boot (systemd service)
sudo tee /etc/systemd/system/nvidia-power-on.service <<'EOF'
[Unit]
Description=Force NVIDIA GPU power on
After=multi-user.target

[Service]
Type=oneshot
ExecStart=/bin/bash -c 'echo on > /sys/bus/pci/devices/0000:01:00.0/power/control'
RemainAfterExit=yes

[Install]
WantedBy=multi-user.target
EOF

sudo systemctl enable nvidia-power-on.service
```

### 4.2 Re-enable Services

```bash
sudo systemctl enable --now nvidia-cdi-refresh.service
sudo systemctl enable --now nvidia-persistenced.service 2>/dev/null || true
```

---

## Troubleshooting

| Symptom | Cause | Fix |
|---------|-------|-----|
| `Xid 120` / `Xid 154` in dmesg | RTD3 power state conflict | Force `power/control=on` + `NVreg_DynamicPowerManagement=0` |
| "No transaction target" / PCIe not found | Loader didn't enumerate GPU | Check Secure Boot OFF, CSM OFF, UEFI mode |
| OVR race times out | WPR window missed, stale OVR | Clear `0x820a40`, ensure SBR completed, increase `--sync-timeout-ms` |
| Driver loads but shows 20 SM | SBR not done or FLR used instead | **Must use SBR**, not FLR |
| `devmem` fails: "Operation not permitted" | `CONFIG_STRICT_DEVMEM=y` | Boot with `iomem=relaxed` kernel parameter |
| `nvidia-cdi-refresh` restarts modules | Service auto-restarts | `systemctl disable --now nvidia-cdi-refresh.service` before unlock |

---

## Automation

PR [#556](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/556) merged the one-shot automation into `--ovr-race` itself: on a live card it performs steps 3.1–3.7 of this guide (services/containers/holders takedown, module unload, SBR, PCI-CMD fix, timed sandwich, module reload, verification) as one command, restoring everything in a `finally` path on failure or interrupt. `--dry-run` validates the plan read-only first:

```bash
sudo python3 tools/diag-unlock.py --bdf 0000:01:00.0 --ovr-race --sync-wpr --dry-run
```

> **Note**: `--ovr-auto` from the original #555 local patch no longer exists as a separate flag; its behaviour is the `--ovr-race` default. The manual steps above remain the reference for what the tool does under the hood.

---

## References

- Issue [#555](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/555) — Original AD107 report
- Issue [#237](https://github.com/physicsdolphin/nv-uefi-unlocker/issues/237) — Driver reload order
- PR [#556](https://github.com/physicsdolphin/nv-uefi-unlocker/pull/556) — `--ovr-race` complete Linux transaction
- [Linux OVR hot reload: mechanism and #555 field evidence](linux-ovr-hot-reload.en.md) — why SBR and not FLR
- `docs/compatibility.en.md` — Compatibility matrix
- `docs/community-reports.en.md` — Community hardware reports