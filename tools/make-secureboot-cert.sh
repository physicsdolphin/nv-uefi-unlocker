#!/usr/bin/env bash
# make-secureboot-cert.sh - per-machine Secure Boot signing kit for
# nv-uefi-unlocker. GPL-2.0.
#
# Route A: generate ONE code-signing certificate for THIS machine (RSA3072,
# 10 years, CN=NVUU-SB-<hostname>-<date>), export the DER .cer for firmware db
# enrollment, optionally sign BOOTX64.EFI with sbsign, and print the walkthrough.
#
# Route B: generate the same kind of per-machine MOK key/certificate, add the
# .sbat section that shim >= 15.3 requires, sign the second-stage loader as
# grubx64.efi, optionally fetch shim/mmx64 from the distribution, and stage the
# four-file EFI/BOOT layout. --hash-enroll skips the key and signature and
# leaves the patched loader for MokManager's "Enroll hash from disk".
#
# Route A+B: both artifact sets from the same certificate. A stays at the
# output root; B goes to <out>/route-b/.
#
# Trust model: per-machine. The .cer/.der trusts exactly the binaries signed
# with THIS key - keep the private key private, never reuse across machines,
# and re-sign on every loader update (the signature covers bytes; assets/*.bin
# are not PE-verified and need no signing).
#
# Route B needs Linux (or WSL) binutils + sbsigntool by default. Pass
# --pe-sbat PATH to use the native PE section tool and drop the objcopy
# dependency. On Windows use make-secureboot-cert.ps1; it prefers pe-sbat.exe
# and falls back to WSL objcopy, signing natively with signtool.
#
# Usage: ./make-secureboot-cert.sh [options] [outdir] [path-to-BOOTX64.EFI]
set -euo pipefail
export LC_ALL=C

ROUTE=A
OUT=""
SIGN=""
SHIM=""
MMX=""
USB_ROOT=""
SBAT_VER=""
PE_SBAT=""
HASH_ENROLL=0
CHECK=0
FORCE=0
NO_SHIM=0

usage() {
  cat <<'EOF'
Usage: ./make-secureboot-cert.sh [options] [outdir] [path-to-BOOTX64.EFI]

Route selection:
  --route A|B|AB       A = firmware db self-sign (default); B = MOK + shim;
                       AB = both, one certificate. Case-insensitive.

Common:
  --subject NAME       CN prefix (default: NVUU-SB)
  --force              Overwrite existing artifacts; allow a usb-root that
                       looks like the system ESP.
  --check              Check tools/PE state and print the plan; write nothing.

Route B:
  --shim PATH          Microsoft-signed shimx64.efi (auto-detect if omitted).
  --mmx64 PATH         MokManager mmx64.efi (auto-detect if omitted).
  --no-shim            Produce grubx64.efi only; skip shim detection/staging.
  --usb-root PATH      Stage EFI/BOOT/{BOOTX64.EFI,grubx64.efi,mmx64.efi,MOK.der}
                       into PATH; existing files are backed up. Assets at the
                       volume root are never touched.
  --sbat-version VER   SBAT component version (default: read the EFI banner,
                       fallback 1).
  --pe-sbat PATH       Native pe-sbat executable; replaces the objcopy
                       dependency (objdump is still used for field checks).
  --hash-enroll        Hash-enrollment variant: no key, no signature, no
                       MOK.der. MokManager enrols the PE image hash.

Examples:
  ./make-secureboot-cert.sh --route A out BOOTX64.EFI
  ./make-secureboot-cert.sh --route B --sign BOOTX64.EFI --usb-root /media/stick
  ./make-secureboot-cert.sh --route AB BOOTX64.EFI --out out --shim shimx64.efi.signed --mmx64 mmx64.efi
  ./make-secureboot-cert.sh --route B --hash-enroll --sign BOOTX64.EFI --out out

Route B requires Linux or WSL (objdump, sbsign, sbverify; objcopy only when
--pe-sbat is not used). Git-Bash on Windows has no usable binutils/sbsign; use
make-secureboot-cert.ps1 there.
EOF
}

die() { printf 'ERROR: %s\n' "$*" >&2; exit 1; }
warn() { printf 'WARN: %s\n' "$*" >&2; }
say() { printf '%s\n' "$*"; }

# Positional compatibility: [outdir] [sign-target].
positional() {
  if [ -z "$OUT" ]; then
    OUT=$1
  elif [ -z "$SIGN" ]; then
    SIGN=$1
  else
    die "too many positional arguments: $1"
  fi
}

while [ $# -gt 0 ]; do
  case "$1" in
    --route)
      [ $# -ge 2 ] || die "--route needs a value"
      ROUTE=$(printf '%s' "$2" | tr '[:lower:]' '[:upper:]'); shift 2 ;;
    --route=*)
      ROUTE=$(printf '%s' "${1#*=}" | tr '[:lower:]' '[:upper:]'); shift ;;
    --out)
      [ $# -ge 2 ] || die "--out needs a value"
      OUT=$2; shift 2 ;;
    --out=*)
      OUT=${1#*=}; shift ;;
    --sign)
      [ $# -ge 2 ] || die "--sign needs a value"
      SIGN=$2; shift 2 ;;
    --sign=*)
      SIGN=${1#*=}; shift ;;
    --subject)
      [ $# -ge 2 ] || die "--subject needs a value"
      SUBJECT=$2; shift 2 ;;
    --subject=*)
      SUBJECT=${1#*=}; shift ;;
    --shim)
      [ $# -ge 2 ] || die "--shim needs a value"
      SHIM=$2; shift 2 ;;
    --shim=*)
      SHIM=${1#*=}; shift ;;
    --mmx64)
      [ $# -ge 2 ] || die "--mmx64 needs a value"
      MMX=$2; shift 2 ;;
    --mmx64=*)
      MMX=${1#*=}; shift ;;
    --usb-root)
      [ $# -ge 2 ] || die "--usb-root needs a value"
      USB_ROOT=$2; shift 2 ;;
    --usb-root=*)
      USB_ROOT=${1#*=}; shift ;;
    --sbat-version)
      [ $# -ge 2 ] || die "--sbat-version needs a value"
      SBAT_VER=$2; shift 2 ;;
    --sbat-version=*)
      SBAT_VER=${1#*=}; shift ;;
    --pe-sbat)
      [ $# -ge 2 ] || die "--pe-sbat needs a value"
      PE_SBAT=$2; shift 2 ;;
    --pe-sbat=*)
      PE_SBAT=${1#*=}; shift ;;
    --hash-enroll)
      HASH_ENROLL=1; shift ;;
    --check)
      CHECK=1; shift ;;
    --force)
      FORCE=1; shift ;;
    --no-shim)
      NO_SHIM=1; shift ;;
    -h|--help)
      usage; exit 0 ;;
    --)
      shift
      while [ $# -gt 0 ]; do positional "$1"; shift; done
      break ;;
    -*)
      die "unknown option: $1 (try --help)" ;;
    *)
      positional "$1"; shift ;;
  esac
done

OUT=${OUT:-.}
SUBJECT=${SUBJECT:-NVUU-SB}

case "$ROUTE" in
  A) DO_A=1; DO_B=0 ;;
  B) DO_A=0; DO_B=1 ;;
  AB) DO_A=1; DO_B=1 ;;
  *) die "invalid --route '$ROUTE' (use A, B or AB)" ;;
esac

if [ "$HASH_ENROLL" -eq 1 ] && [ "$DO_A" -eq 1 ] && [ "$DO_B" -eq 0 ]; then
  die "--hash-enroll is a Route B variant; use --route B or --route AB"
fi
if [ -n "$USB_ROOT" ] && [ "$DO_B" -eq 0 ]; then
  die "--usb-root stages the Route B four-file layout; use --route B or AB"
fi
if [ -n "$SHIM" ] || [ -n "$MMX" ] || [ "$NO_SHIM" -eq 1 ] || [ -n "$PE_SBAT" ]; then
  [ "$DO_B" -eq 1 ] || die "shim/mmx/pe-sbat options are Route B only"
fi
if [ -n "$USB_ROOT" ] && [ "$NO_SHIM" -eq 1 ]; then
  die "--usb-root needs shim and mmx64; do not combine it with --no-shim"
fi

# Route B hash enrollment needs no MOK key at all, even when Route A also runs.
MOK_NEEDED=1
if [ "$DO_B" -eq 1 ] && [ "$HASH_ENROLL" -eq 1 ]; then
  MOK_NEEDED=0
fi

need_tool() {
  command -v "$1" >/dev/null 2>&1
}

missing=""
note_missing() {
  if ! need_tool "$1"; then
    missing="$missing $1"
  fi
}

# --- small PE/objdump helpers -------------------------------------------------

is_pe() {
  objdump -f "$1" 2>/dev/null | grep -i 'file format pei-' >/dev/null
}

pe_field() {
  objdump -p "$1" 2>/dev/null | awk -v k="$2" '$1 == k && !done { print $2; done = 1 }'
}

section_count() {
  objdump -h "$1" 2>/dev/null | awk '/^[[:space:]]*[0-9]+[[:space:]]/ { n++ } END { print n + 0 }'
}

has_sbat() {
  objdump -h "$1" 2>/dev/null | grep -E '^[[:space:]]*[0-9]+[[:space:]]+\.sbat([[:space:]]|$)' >/dev/null
}

section_vma() {
  objdump -h "$1" 2>/dev/null | awk -v s="$2" '$2 == s && !done { print $4; done = 1 }'
}

section_vsize() {
  objdump -h "$1" 2>/dev/null | awk -v s="$2" '$2 == s && !done { print $3; done = 1 }'
}

add_sbat_section() {
  local input=$1 output=$2 sbat=$3 vma=$4
  if [ -n "$PE_SBAT" ]; then
    "$PE_SBAT" add-sbat --input "$input" --output "$output" --sbat "$sbat"
  else
    objcopy --add-section ".sbat=$sbat" --change-section-vma ".sbat=$vma" "$input" "$output"
  fi
}

hex2dec() {
  local v=${1#0x}
  v=${v#0X}
  [ -n "$v" ] || die "empty hex value"
  printf '%d' "0x$v"
}

align_up() {
  local v=$1 a=$2
  [ "$a" -gt 0 ] || die "invalid SectionAlignment 0"
  printf '%d' $(( (v + a - 1) / a * a ))
}

is_signed() {
  # Certificate Table is data-directory entry 4; size != 0 means signed.
  # objdump always prints the entry (labelled "Security Directory"). Do not
  # fall back to `sbverify --list`: it exits 0 even when it says
  # "No signature table present".
  local size
  size=$(objdump -p "$1" 2>/dev/null | awk '$1 == "Entry" && $2 == "4" && !done { print $4; done = 1 }')
  [ -n "$size" ] || return 1
  [ "$(hex2dec "$size")" -ne 0 ]
}

banner_version() {
  local line
  line=$(grep -a -o 'nv-uefi-unlocker v[0-9][0-9A-Za-z._-]*' "$1" 2>/dev/null | sed -n '1p' || true)
  if [ -n "$line" ]; then
    printf '%s' "${line##* v}"
  fi
}

sanitize_ver() {
  printf '%s' "$1" | tr -c 'A-Za-z0-9._-' '_'
}

sha256_of() {
  if need_tool sha256sum; then
    sha256sum "$1" | awk '{print $1}'
  elif need_tool shasum; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    printf 'unavailable'
  fi
}

shim_sbat_version() {
  local line
  line=$(grep -a -o 'shim,1,[^,]*,[^,]*,[^,]*' "$1" 2>/dev/null | sed -n '1p' || true)
  if [ -n "$line" ]; then
    printf '%s' "$line" | cut -d, -f5
  fi
}

warn_if_old_shim() {
  local ver=$1 maj min rest
  [ -n "$ver" ] || { warn "shim SBAT version not found; shim >= 15.3 is required for the SBAT check"; return; }
  maj=${ver%%.*}
  rest=${ver#*.}
  min=${rest%%.*}
  case "$maj$min" in
    ''|*[!0-9]*) warn "cannot parse shim version '$ver'; expected >= 15.3"; return ;;
  esac
  if [ "$maj" -lt 15 ] || { [ "$maj" -eq 15 ] && [ "$min" -lt 3 ]; }; then
    warn "shim SBAT version $ver is < 15.3; that shim does not enforce SBAT and its behaviour is not verified by this project"
  fi
}

detect_shim() {
  local p
  if [ -z "$SHIM" ]; then
    for p in \
      /usr/lib/shim/shimx64.efi.signed \
      /usr/lib/shim/shimx64.efi \
      /usr/share/shim-signed/shimx64.efi \
      /usr/lib/shim-signed/shimx64.efi \
      /boot/efi/EFI/ubuntu/shimx64.efi \
      /boot/efi/EFI/fedora/shimx64.efi \
      /boot/efi/EFI/debian/shimx64.efi \
      /boot/efi/EFI/opensuse/shimx64.efi; do
      if [ -f "$p" ]; then SHIM=$p; break; fi
    done
  fi
  if [ -z "$MMX" ] && [ -n "$SHIM" ]; then
    for p in \
      "$(dirname "$SHIM")/mmx64.efi" \
      /usr/lib/shim/mmx64.efi \
      /usr/share/shim-signed/mmx64.efi \
      /usr/lib/shim-signed/mmx64.efi \
      /boot/efi/EFI/ubuntu/mmx64.efi \
      /boot/efi/EFI/fedora/mmx64.efi \
      /boot/efi/EFI/debian/mmx64.efi \
      /boot/efi/EFI/opensuse/mmx64.efi; do
      if [ -f "$p" ]; then MMX=$p; break; fi
    done
  fi
}

ensure_writable() {
  if [ -e "$1" ] && [ "$FORCE" -ne 1 ]; then
    die "refusing to overwrite '$1' (use --force)"
  fi
}

# MSYS/Windows-native openssl cannot open MSYS virtual paths; no-op on Linux.
to_native() {
  if need_tool cygpath; then cygpath -w "$1"; else printf '%s' "$1"; fi
}

# --- tool checks --------------------------------------------------------------

if [ "$DO_A" -eq 1 ]; then
  note_missing openssl
fi
if [ "$DO_B" -eq 1 ]; then
  note_missing objdump
  if [ -n "$PE_SBAT" ]; then
    if [ ! -x "$PE_SBAT" ]; then
      missing="$missing pe-sbat"
    elif ! "$PE_SBAT" --version 2>/dev/null | grep -q '^pe-sbat '; then
      die "not a usable pe-sbat executable: $PE_SBAT"
    fi
  else
    note_missing objcopy
  fi
  if [ "$MOK_NEEDED" -eq 1 ]; then
    note_missing openssl
  fi
fi
if [ -n "$SIGN" ] && { [ "$DO_A" -eq 1 ] || { [ "$DO_B" -eq 1 ] && [ "$HASH_ENROLL" -eq 0 ]; }; }; then
  note_missing sbsign
  note_missing sbverify
fi

if [ -n "$missing" ]; then
  say "Missing tools:$missing"
  say "  Debian/Ubuntu: apt install sbsigntool binutils openssl"
  say "  Fedora:        dnf install sbsigntools binutils openssl"
  say "  Arch:          pacman -S sbsigntools binutils openssl"
  say "Route A can still generate the certificate, but signing needs sbsign/sbverify."
  say "For Route B, --pe-sbat PATH replaces the objcopy dependency (objdump is still needed)."
  if [ "$CHECK" -eq 1 ]; then exit 1; fi
  die "install the missing tools and retry"
fi

# Validate the loader before generating any keys, so a signed/non-PE input
# does not leave a fresh private key behind.
if [ -n "$SIGN" ]; then
  [ -f "$SIGN" ] || die "loader not found: $SIGN"
  if [ "$DO_B" -eq 1 ]; then
    is_pe "$SIGN" || die "Route B input is not a PE image: $SIGN"
    if is_signed "$SIGN"; then
      die "Route B input is already signed; pass the unsigned BOOTX64.EFI (add .sbat before signing)"
    fi
  fi
fi

# --- certificate generation ---------------------------------------------------

HN=$(hostname 2>/dev/null | tr -c 'A-Za-z0-9_-' '_' | sed 's/_*$//' || true)
[ -n "$HN" ] || HN=nvuefi
CN="${SUBJECT}-${HN}-$(date +%Y%m%d)"

A_KEY=""
A_CRT=""
A_DER=""
B_KEY=""
B_CRT=""
B_DER=""
B_DIR="$OUT/route-b"

if [ "$DO_A" -eq 1 ] && [ "$CHECK" -eq 0 ]; then
  A_KEY="$OUT/$CN.key"
  A_CRT="$OUT/$CN.pem"
  A_DER="$OUT/$CN.cer"
  mkdir -p "$OUT"
  ensure_writable "$A_KEY"
  ensure_writable "$A_CRT"
  ensure_writable "$A_DER"
  say "[1/4] generating per-machine code-signing cert (RSA3072, 10y): CN=$CN"
  MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' openssl req -new -x509 -newkey rsa:3072 -nodes -days 3650 \
    -subj "/CN=$CN/" \
    -addext "keyUsage=digitalSignature" \
    -addext "extendedKeyUsage=codeSigning" \
    -keyout "$(to_native "$A_KEY")" -out "$(to_native "$A_CRT")"
  openssl x509 -in "$(to_native "$A_CRT")" -outform DER -out "$(to_native "$A_DER")"
  chmod 600 "$A_KEY"
  say "      wrote $A_KEY / $A_CRT / $A_DER"
elif [ "$DO_A" -eq 1 ] && [ "$CHECK" -eq 1 ]; then
  A_KEY="$OUT/$CN.key"
  A_CRT="$OUT/$CN.pem"
  A_DER="$OUT/$CN.cer"
  say "[check] would generate $A_KEY / $A_CRT / $A_DER"
fi

if [ "$DO_B" -eq 1 ]; then
  B_KEY="$B_DIR/MOK.key"
  B_CRT="$B_DIR/MOK.crt"
  B_DER="$B_DIR/MOK.der"
  if [ "$MOK_NEEDED" -eq 1 ]; then
    if [ "$DO_A" -eq 1 ]; then
      if [ "$CHECK" -eq 0 ]; then
        mkdir -p "$B_DIR"
        ensure_writable "$B_KEY"
        ensure_writable "$B_CRT"
        ensure_writable "$B_DER"
        cp "$A_KEY" "$B_KEY"; cp "$A_CRT" "$B_CRT"; cp "$A_DER" "$B_DER"
        chmod 600 "$B_KEY"
        say "      Route B uses the same certificate: $B_KEY / $B_CRT / $B_DER"
      else
        say "[check] would reuse the Route A certificate as $B_KEY / $B_CRT / $B_DER"
      fi
    else
      if [ "$CHECK" -eq 1 ]; then
        say "[check] would generate $B_KEY / $B_CRT / $B_DER"
      else
        mkdir -p "$B_DIR"
        ensure_writable "$B_KEY"
        ensure_writable "$B_CRT"
        ensure_writable "$B_DER"
        say "[1/4] generating per-machine MOK cert (RSA3072, 10y): CN=$CN"
        MSYS_NO_PATHCONV=1 MSYS2_ARG_CONV_EXCL='*' openssl req -new -x509 -newkey rsa:3072 -nodes -days 3650 \
          -subj "/CN=$CN/" \
          -addext "keyUsage=digitalSignature" \
          -addext "extendedKeyUsage=codeSigning" \
          -keyout "$(to_native "$B_KEY")" -out "$(to_native "$B_CRT")"
        openssl x509 -in "$(to_native "$B_CRT")" -outform DER -out "$(to_native "$B_DER")"
        chmod 600 "$B_KEY"
        say "      wrote $B_KEY / $B_CRT / $B_DER"
      fi
    fi
  else
    say "      hash-enrollment variant: no MOK key/certificate generated"
  fi
fi

# --- Route A: sign the loader ------------------------------------------------

A_SIGNED=""
if [ "$DO_A" -eq 1 ] && [ -n "$SIGN" ]; then
  A_SIGNED="${SIGN}.signed"
  if [ "$CHECK" -eq 1 ]; then
    say "[check] would sbsign $SIGN -> $A_SIGNED"
  else
    ensure_writable "$A_SIGNED"
    say "[3/4] signing $SIGN (Route A: firmware db)"
    sbsign --key "$A_KEY" --cert "$A_CRT" --output "$A_SIGNED" "$SIGN"
    sbverify --cert "$A_CRT" "$A_SIGNED" >/dev/null
    say "      wrote $A_SIGNED"
    say "      sha256 $(sha256_of "$A_SIGNED")"
  fi
elif [ "$DO_A" -eq 1 ] && [ "$CHECK" -eq 0 ]; then
  say "[3/4] no sign target given - sign later:"
  say "      sbsign --key '$A_KEY' --cert '$A_CRT' <BOOTX64.EFI>"
fi

# --- Route B: .sbat, sign, stage ---------------------------------------------

B_PATCHED=""
B_GRUB=""
STAGED_SHIM=0
if [ "$DO_B" -eq 1 ]; then
  if [ "$CHECK" -eq 0 ]; then mkdir -p "$B_DIR/EFI/BOOT"; fi
  if [ -z "$SIGN" ]; then
    say "[2/4] no loader given - Route B steps after signing:"
    if [ "$HASH_ENROLL" -eq 0 ]; then
      say "      objdump -h BOOTX64.EFI | grep -i sbat"
      say "      # if absent, run: pe-sbat add-sbat --input BOOTX64.EFI --output BOOTX64.grub.efi --sbat sbat.csv"
      say "      # fallback: VMA = ImageBase + align_up(SizeOfImage, SectionAlignment); objcopy --add-section .sbat=sbat.csv --change-section-vma .sbat=<VMA> BOOTX64.EFI BOOTX64.grub.efi"
      say "      sbsign --key '$B_KEY' --cert '$B_CRT' --output grubx64.efi BOOTX64.grub.efi"
      say "      sbverify --cert '$B_CRT' grubx64.efi"
    else
      say "      objdump -h BOOTX64.EFI | grep -i sbat"
      say "      # add .sbat as above, then enrol the PE image hash in MokManager"
      say "      # ('Enroll hash from disk' -> grubx64.efi; never a Get-FileHash value)"
    fi
  else
    say "[2/4] Route B: checking $SIGN"
    is_pe "$SIGN" || die "Route B input is not a PE image: $SIGN"
    if is_signed "$SIGN"; then
      die "Route B input is already signed; pass the unsigned BOOTX64.EFI (add .sbat before signing)"
    fi

    if has_sbat "$SIGN"; then
      say "      .sbat already present; skipping section patch"
      B_PATCHED=$SIGN
    else
      IMAGEBASE_RAW=$(pe_field "$SIGN" ImageBase)
      SIZEOFIMAGE_RAW=$(pe_field "$SIGN" SizeOfImage)
      ALIGN_RAW=$(pe_field "$SIGN" SectionAlignment)
      [ -n "$IMAGEBASE_RAW" ] && [ -n "$SIZEOFIMAGE_RAW" ] && [ -n "$ALIGN_RAW" ] \
        || die "cannot read ImageBase/SizeOfImage/SectionAlignment from $SIGN"
      IMAGEBASE=$(hex2dec "$IMAGEBASE_RAW")
      SIZEOFIMAGE=$(hex2dec "$SIZEOFIMAGE_RAW")
      ALIGN=$(hex2dec "$ALIGN_RAW")
      VMA=$(( IMAGEBASE + SIZEOFIMAGE ))
      if [ $(( SIZEOFIMAGE % ALIGN )) -ne 0 ]; then
        VMA=$(( IMAGEBASE + $(align_up "$SIZEOFIMAGE" "$ALIGN") ))
      fi
      say "      ImageBase=$(printf '0x%x' "$IMAGEBASE") SizeOfImage=$(printf '0x%x' "$SIZEOFIMAGE") SectionAlignment=$(printf '0x%x' "$ALIGN")"
      say "      .sbat VMA = $(printf '0x%x' "$VMA")"

      if [ -z "$SBAT_VER" ]; then
        SBAT_VER=$(banner_version "$SIGN" || true)
      fi
      [ -n "$SBAT_VER" ] || SBAT_VER=1
      SBAT_VER=$(sanitize_ver "$SBAT_VER")
      [ -n "$SBAT_VER" ] || SBAT_VER=1

      SBAT_FILE="$B_DIR/sbat.csv"
      if [ "$CHECK" -eq 0 ]; then
        ensure_writable "$SBAT_FILE"
        printf '%s\n%s\n' \
          'sbat,1,SBAT Version,sbat,1,https://github.com/rhboot/shim/blob/main/SBAT.md' \
          "nvuefi,1,nv-uefi-unlocker,nv-uefi-unlocker,$SBAT_VER,https://github.com/physicsdolphin/nv-uefi-unlocker" \
          > "$SBAT_FILE"
      fi

      B_PATCHED="$B_DIR/BOOTX64.sbat.efi"
      VMA_ARG=$(printf '0x%x' "$VMA")
      if [ -n "$PE_SBAT" ]; then
        say "      patch tool: $PE_SBAT (native)"
      else
        say "      patch tool: objcopy (binutils)"
      fi
      if [ "$CHECK" -eq 1 ]; then
        if [ -n "$PE_SBAT" ]; then
          say "[check] would write sbat.csv and run pe-sbat add-sbat --input $SIGN --output $B_PATCHED --sbat $SBAT_FILE"
        else
          say "[check] would write sbat.csv and run objcopy --add-section .sbat=$SBAT_FILE --change-section-vma .sbat=$VMA_ARG $SIGN $B_PATCHED"
        fi
      else
        ensure_writable "$B_PATCHED"
        add_sbat_section "$SIGN" "$B_PATCHED" "$SBAT_FILE" "$VMA_ARG"
        OLD_COUNT=$(section_count "$SIGN")
        NEW_COUNT=$(section_count "$B_PATCHED")
        [ "$NEW_COUNT" -eq $(( OLD_COUNT + 1 )) ] \
          || die "section count did not grow: $OLD_COUNT -> $NEW_COUNT"
        has_sbat "$B_PATCHED" || die "patch output has no .sbat section"
        ACTUAL_SIZE=$(hex2dec "$(pe_field "$B_PATCHED" SizeOfImage)")
        EXPECTED_SIZE=$(( $(align_up "$SIZEOFIMAGE" "$ALIGN") + $(align_up "$(wc -c < "$SBAT_FILE")" "$ALIGN") ))
        [ "$ACTUAL_SIZE" -eq "$EXPECTED_SIZE" ] \
          || die "SizeOfImage mismatch: expected 0x$(printf '%x' "$EXPECTED_SIZE"), got 0x$(printf '%x' "$ACTUAL_SIZE")"
        ACTUAL_VMA=$(hex2dec "$(section_vma "$B_PATCHED" .sbat)")
        [ "$ACTUAL_VMA" -eq "$VMA" ] \
          || die ".sbat VMA mismatch: expected 0x$(printf '%x' "$VMA"), got 0x$(printf '%x' "$ACTUAL_VMA")"
        ACTUAL_VSIZE=$(hex2dec "$(section_vsize "$B_PATCHED" .sbat)")
        EXPECTED_VSIZE=$(wc -c < "$SBAT_FILE")
        [ "$ACTUAL_VSIZE" -eq "$EXPECTED_VSIZE" ] \
          || die ".sbat VirtualSize mismatch: expected 0x$(printf '%x' "$EXPECTED_VSIZE"), got 0x$(printf '%x' "$ACTUAL_VSIZE")"
        say "      .sbat added: sections $OLD_COUNT -> $NEW_COUNT, SizeOfImage 0x$(printf '%x' "$SIZEOFIMAGE") -> 0x$(printf '%x' "$ACTUAL_SIZE")"
      fi
    fi

    B_GRUB="$B_DIR/grubx64.efi"
    if [ "$CHECK" -eq 1 ]; then
      if [ "$HASH_ENROLL" -eq 0 ]; then
        say "[check] would sbsign $B_PATCHED -> $B_GRUB"
      else
        say "[check] would copy $B_PATCHED -> $B_GRUB (hash enrollment, unsigned)"
      fi
    else
      ensure_writable "$B_GRUB"
      if [ "$HASH_ENROLL" -eq 0 ]; then
        say "[3/4] signing $B_PATCHED (Route B: MOK)"
        sbsign --key "$B_KEY" --cert "$B_CRT" --output "$B_GRUB" "$B_PATCHED"
        sbverify --cert "$B_CRT" "$B_GRUB" >/dev/null
        has_sbat "$B_GRUB" || die "signing removed the .sbat section"
        say "      wrote $B_GRUB"
      else
        cp "$B_PATCHED" "$B_GRUB"
        say "      wrote $B_GRUB (hash enrollment: unsigned; MokManager hashes the PE image)"
      fi
      say "      sha256 $(sha256_of "$B_GRUB")"
    fi

    # shim / MokManager
    if [ "$NO_SHIM" -eq 0 ]; then
      if [ -z "$SHIM" ] || [ -z "$MMX" ]; then
        detect_shim
      fi
      if [ -n "$SHIM" ] && [ -n "$MMX" ]; then
        [ -f "$SHIM" ] || die "shim not found: $SHIM"
        [ -f "$MMX" ] || die "mmx64 not found: $MMX"
        is_pe "$SHIM" || warn "shim does not look like a PE image: $SHIM"
        is_pe "$MMX" || warn "mmx64 does not look like a PE image: $MMX"
        if need_tool sbverify; then
          if ! sbverify --list "$SHIM" 2>/dev/null | grep -i 'microsoft' >/dev/null; then
            warn "shim signer does not look like Microsoft: $SHIM"
          fi
        fi
        SHIM_VER=$(shim_sbat_version "$SHIM" || true)
        [ -n "$SHIM_VER" ] && say "      shim SBAT version: $SHIM_VER"
        warn_if_old_shim "$SHIM_VER"
        if [ "$CHECK" -eq 0 ]; then
          ensure_writable "$B_DIR/EFI/BOOT/BOOTX64.EFI"
          ensure_writable "$B_DIR/EFI/BOOT/mmx64.efi"
          ensure_writable "$B_DIR/EFI/BOOT/grubx64.efi"
          cp "$SHIM" "$B_DIR/EFI/BOOT/BOOTX64.EFI"
          cp "$MMX" "$B_DIR/EFI/BOOT/mmx64.efi"
          cp "$B_GRUB" "$B_DIR/EFI/BOOT/grubx64.efi"
          if [ "$HASH_ENROLL" -eq 0 ]; then
            ensure_writable "$B_DIR/EFI/BOOT/MOK.der"
            cp "$B_DER" "$B_DIR/EFI/BOOT/MOK.der"
            say "      staged $B_DIR/EFI/BOOT/{BOOTX64.EFI,grubx64.efi,mmx64.efi,MOK.der}"
          else
            say "      staged $B_DIR/EFI/BOOT/{BOOTX64.EFI,grubx64.efi,mmx64.efi}"
          fi
          STAGED_SHIM=1
        else
          say "[check] would stage shim=$SHIM mmx64=$MMX under $B_DIR/EFI/BOOT"
        fi
      else
        warn "shim/mmx64 not found; grubx64.efi was produced but the four-file layout is incomplete"
        say "      Install shim-signed / shim-x64 or pass --shim and --mmx64."
      fi
    fi
  fi
fi

# --- USB staging --------------------------------------------------------------

stage_usb() {
  local root=$1 dest stamp f src
  [ -d "$root" ] || die "usb-root is not a directory: $root"
  if [ -f "$root/EFI/Microsoft/Boot/bootmgfw.efi" ] && [ "$FORCE" -ne 1 ]; then
    die "$root looks like the system ESP (EFI/Microsoft/Boot/bootmgfw.efi); refusing without --force"
  fi
  dest="$root/EFI/BOOT"
  mkdir -p "$dest"
  stamp=$(date +%Y%m%d-%H%M%S)
  for f in BOOTX64.EFI grubx64.efi mmx64.efi; do
    [ -f "$B_DIR/EFI/BOOT/$f" ] || die "staging source missing: $B_DIR/EFI/BOOT/$f (shim/mmx64 not found?)"
  done
  if [ "$HASH_ENROLL" -eq 0 ]; then
    [ -f "$B_DIR/EFI/BOOT/MOK.der" ] || die "staging source missing: $B_DIR/EFI/BOOT/MOK.der"
  fi
  for f in BOOTX64.EFI grubx64.efi mmx64.efi; do
    src="$B_DIR/EFI/BOOT/$f"
    if [ -e "$dest/$f" ]; then
      local bak="$dest/$f.bak-$stamp" n=1
      while [ -e "$bak" ]; do bak="$dest/$f.bak-$stamp-$n"; n=$((n + 1)); done
      cp "$dest/$f" "$bak"
      say "      backup $dest/$f -> $bak"
    fi
    cp "$src" "$dest/$f"
    cmp "$src" "$dest/$f" || die "copy verification failed: $dest/$f"
  done
  if [ "$HASH_ENROLL" -eq 0 ]; then
    src="$B_DIR/EFI/BOOT/MOK.der"
    if [ -e "$dest/MOK.der" ]; then
      local bak="$dest/MOK.der.bak-$stamp" n=1
      while [ -e "$bak" ]; do bak="$dest/MOK.der.bak-$stamp-$n"; n=$((n + 1)); done
      cp "$dest/MOK.der" "$bak"
      say "      backup $dest/MOK.der -> $bak"
    fi
    cp "$src" "$dest/MOK.der"
    cmp "$src" "$dest/MOK.der" || die "copy verification failed: $dest/MOK.der"
  fi
  if ! compgen -G "$root/*.bin" >/dev/null 2>&1; then
    warn "no *.bin assets at $root; run make-usbroot first (assets stay at the volume root)"
  fi
  say "      staged four-file layout into $dest"
}

if [ -n "$USB_ROOT" ]; then
  if [ "$CHECK" -eq 1 ]; then
    say "[check] would stage $B_DIR/EFI/BOOT into $USB_ROOT/EFI/BOOT with backups"
  else
    [ -n "$B_GRUB" ] || die "--usb-root needs a built grubx64.efi (pass a loader with --sign)"
    stage_usb "$USB_ROOT"
  fi
fi

# --- final walkthrough --------------------------------------------------------

if [ "$DO_A" -eq 1 ]; then
  cat <<EOF

Route A (firmware db) artifacts:
  $A_KEY
  $A_CRT
  $A_DER   <- enroll THIS into db (append only)
EOF
  if [ -n "$SIGN" ] && [ "$CHECK" -eq 0 ]; then
    cat <<EOF
  $A_SIGNED   <- signed loader
EOF
  fi
  cat <<'EOF'

BIOS db enrollment (route A - APPEND only, never delete factory keys):
  1. Suspend BitLocker first (PCR7 changes): Suspend-BitLocker -RebootCount 1
  2. Copy the .cer onto the FAT32 USB stick.
  3. BIOS -> Security -> Secure Boot -> Key Management -> Authorized Signatures (db) -> Append.
  4. Select the .cer from the USB volume, save, reboot.
EOF
fi

if [ "$DO_B" -eq 1 ]; then
  cat <<EOF

Route B (MOK + shim) artifacts:
  $B_DIR/grubx64.efi
EOF
  if [ "$CHECK" -eq 1 ]; then
    say "  (planned - check mode wrote nothing)"
  elif [ -z "$SIGN" ]; then
    say "  (not built - no --sign target)"
  fi
  if [ "$NO_SHIM" -eq 0 ]; then
    if [ "$STAGED_SHIM" -eq 1 ] || [ "$CHECK" -eq 1 ]; then
      cat <<EOF
  $B_DIR/EFI/BOOT/BOOTX64.EFI   (shim)
  $B_DIR/EFI/BOOT/grubx64.efi
  $B_DIR/EFI/BOOT/mmx64.efi
EOF
      if [ "$HASH_ENROLL" -eq 0 ]; then
        cat <<EOF
  $B_DIR/EFI/BOOT/MOK.der
EOF
      fi
    else
      say "  (EFI/BOOT not staged - shim/mmx64 not found)"
    fi
  fi
  if [ "$HASH_ENROLL" -eq 0 ]; then
    cat <<EOF
  $B_KEY   (private key - never copy it to the USB stick)
  $B_CRT
  $B_DER
EOF
  fi
  cat <<'EOF'

Route B steps:
  1. Suspend BitLocker first if enabled.
  2. Put the EFI/BOOT files on the stick (or use --usb-root); assets stay
     at the volume root, never in a subfolder.
  3. First boot: shim reports Verification failed: (0x1A) (expected). Press a
     key inside the 10-second "Press any key to perform MOK management" window.
EOF
  if [ "$HASH_ENROLL" -eq 0 ]; then
    cat <<'EOF'
     MokManager: Enroll key from disk -> MOK.der -> one-time password -> reboot
     and confirm Enroll.
EOF
  else
    cat <<'EOF'
     MokManager: Enroll hash from disk -> grubx64.efi (NOT a Get-FileHash
     value; MOK enrols the PE/Authenticode image hash). Every rebuild needs a
     fresh enrollment because the EFI embeds the build time.
EOF
  fi
  cat <<'EOF'
  4. Normal boots: shim (Microsoft-signed) -> your MOK/hash -> grubx64.efi
     (the unlock loader) -> chain back to bootmgfw, Secure Boot stays on.

Windows: use make-secureboot-cert.ps1. Route B prefers native pe-sbat.exe for
the .sbat patch and falls back to WSL objcopy; signing is native signtool.
See docs/development/native-pe-sbat-tool.md.
EOF
fi
