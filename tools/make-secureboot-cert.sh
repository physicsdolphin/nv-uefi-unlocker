#!/usr/bin/env bash
# make-secureboot-cert.sh - per-machine Secure Boot self-sign kit for
# nv-uefi-unlocker (route A). GPL-2.0.
#
# Generates ONE code-signing certificate for THIS machine (RSA3072, 10 years,
# CN=NVUU-SB-<hostname>-<date>), exports the DER .cer for BIOS db enrollment,
# optionally signs a BOOTX64.EFI with sbsign, and prints the walkthrough.
#
# Trust model: per-machine. The .cer you enroll trusts exactly the binaries
# signed with THIS key - keep the .key private, never reuse across machines,
# and re-sign on every loader update (the signature covers bytes; assets/*.bin
# are not PE-verified and need no signing).
#
# Usage: ./make-secureboot-cert.sh [outdir] [path-to-BOOTX64.EFI]
set -euo pipefail

OUT=${1:-.}
SIGN=${2:-}
HN=$(hostname 2>/dev/null | tr -c 'A-Za-z0-9_-' '_' | sed 's/_*$//')
CN="NVUU-SB-${HN}-$(date +%Y%m%d)"

mkdir -p "$OUT"
echo "[1/4] generating per-machine code-signing cert (RSA3072, 10y): CN=$CN"
# Native (non-MSYS) openssl builds on Windows cannot open MSYS virtual paths
# (/tmp, /c/...): resolve through cygpath when available. No-op on Linux.
to_native() { if command -v cygpath >/dev/null 2>&1; then cygpath -w "$1"; else printf '%s' "$1"; fi; }
# MSYS_NO_PATHCONV / MSYS2_ARG_CONV_EXCL: stop Git-Bash/MSYS2 from rewriting the
# -subj "/CN=..." argument into a Windows path (harmless no-ops on Linux).
MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' openssl req -new -x509 -newkey rsa:3072 -nodes -days 3650 \
  -subj "/CN=$CN/" \
  -addext "keyUsage=digitalSignature" \
  -addext "extendedKeyUsage=codeSigning" \
  -keyout "$(to_native "$OUT/$CN.key")" -out "$(to_native "$OUT/$CN.pem")"

echo "[2/4] exporting DER certificate for BIOS db enrollment"
openssl x509 -in "$(to_native "$OUT/$CN.pem")" -outform DER -out "$(to_native "$OUT/$CN.cer")"
chmod 600 "$OUT/$CN.key"

if [ -n "$SIGN" ]; then
  echo "[3/4] signing $SIGN"
  if command -v sbsign >/dev/null 2>&1; then
    sbsign --key "$OUT/$CN.key" --cert "$OUT/$CN.pem" "$SIGN"
    echo "      wrote ${SIGN}.signed - put it on the stick as BOOTX64.EFI"
  else
    echo "      sbsign not installed (Debian/Ubuntu: apt install sbsigntool) - sign later:"
    echo "        sbsign --key '$OUT/$CN.key' --cert '$OUT/$CN.pem' '$SIGN'"
  fi
else
  echo "[3/4] no sign target given - sign later:"
  echo "        sbsign --key '$OUT/$CN.key' --cert '$OUT/$CN.pem' <BOOTX64.EFI>"
fi

cat <<EOF
[4/4] done. Files:
  $OUT/$CN.cer  <- enroll THIS into db
  $OUT/$CN.pem  (certificate, PEM)
  $OUT/$CN.key  (PRIVATE key)

BIOS db enrollment (route A - APPEND only, never delete factory keys):
  1. Suspend BitLocker first (PCR7 changes).
  2. Copy $OUT/$CN.cer onto the FAT32 USB stick.
  3. BIOS -> Security -> Secure Boot -> Key Management -> Authorized Signatures (db) -> Append.
  4. Select the .cer from the USB volume, save, reboot.

Trust model: per-machine - this cert trusts only binaries signed with this key.
Keep $OUT/$CN.key private; never reuse across machines. Re-sign on every loader
update. sbat note: rc6+ builds carry an .sbat section; your own CA in db is
unaffected unless an OEM dbx/sbat rule names it.
EOF
