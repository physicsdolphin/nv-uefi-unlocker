#!/usr/bin/env python3
"""Create a deterministic, asset-free fixture layout for the maker copy
harnesses (test-install.sh / test-copy.ps1).

The real make-usbroot layout carries NVIDIA-derived binaries. These harnesses
only exercise the install-copy data-safety contract (fresh copy, idempotent
rerun, foreign-file refusal, marker-gated upgrade), so synthetic bytes are
sufficient and no firmware asset is needed.
"""

from __future__ import annotations

import argparse
import shutil
import sys
from pathlib import Path

FILES = {
    "EFI/BOOT/BOOTX64.EFI": b"MZ synthetic BOOTX64.EFI fixture (not a real image)\n",
    "booter_load_tu10x.bin": b"synthetic booter_load payload\n",
    "fwimage_tu10x.bin": b"synthetic fwimage payload\n",
    "fwsignature_tu10x.bin": b"synthetic fwsignature payload\n",
    "gsp-gate.txt": b"synthetic gsp gate\n",
    "gsp_boot_desc_tu10x.bin": b"synthetic boot descriptor\n",
    "gsp_boot_tu10x.bin": b"synthetic gsp boot image\n",
    "sec2_bl_tu10x.bin": b"synthetic sec2 bootloader\n",
    "v67-tu10x-four-plm.bin": b"synthetic v67 payload\n",
    "tx.ini": b"# synthetic fixture\n",
    "nvuu-stick.json": b'{"project":"nv-uefi-unlocker","fixture":"synthetic"}\n',
}


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("outdir", nargs="?", default=".relcheck/usbroot-fixture")
    args = ap.parse_args()
    root = Path(args.outdir)
    if root.exists():
        shutil.rmtree(root)
    for rel, data in FILES.items():
        dest = root / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_bytes(data)
    print(f"fixture: {root} ({len(FILES)} files)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
