#!/usr/bin/env bash
# enable-iomem-relaxed.sh - one-shot bootloader edit that adds "iomem=relaxed"
# to the kernel command line.
#
# Why: on kernels built with CONFIG_IO_STRICT_DEVMEM=y, a driver-claimed PCI
# BAR cannot be mapped through sysfs resource0 (EINVAL, even as root), so
# tools/diag-unlock.py cannot read BAR0 in-OS. There is no runtime switch:
# iomem=relaxed must be passed on the kernel command line and takes effect on
# the next boot. This script applies the documented workaround for the common
# bootloaders (GRUB/grubby, systemd-boot entries, /etc/kernel/cmdline),
# backing up every file it edits. It never reboots.
#
# Usage:
#   sudo ./tools/enable-iomem-relaxed.sh          add iomem=relaxed
#   sudo ./tools/enable-iomem-relaxed.sh --revert remove it again
#   ./tools/enable-iomem-relaxed.sh --check       read-only status (no root)
#
# Alternative without editing boot settings: sudo python3 tools/diag-unlock.py
# --force-diag (stops related NVIDIA services, unbinds the driver around the
# diagnostic, then re-binds and restarts the services).
#
# SPDX-License-Identifier: GPL-2.0-only

set -u

TOKEN="iomem=relaxed"
MODIFIED=0

say()  { printf '%s\n' "$*"; }
warn() { printf 'WARNING: %s\n' "$*" >&2; }
die()  { printf 'ERROR: %s\n' "$*" >&2; exit 1; }
have() { command -v "$1" >/dev/null 2>&1; }

cmdline_has_token() {
    grep -qE "(^|[[:space:]])${TOKEN}([[:space:]]|$)" /proc/cmdline 2>/dev/null
}

kernel_config_lines() {
    local cfg="/boot/config-$(uname -r)"
    [ -r "$cfg" ] || return 0
    grep -E '^CONFIG_(IO_)?STRICT_DEVMEM=' "$cfg" 2>/dev/null || true
}

backup_file() {
    local f="$1" bak
    bak="${f}.bak.nvuu-iomem.$(date +%Y%m%d-%H%M%S)-$$"
    cp -a "$f" "$bak" && say "backup: $f -> $bak" \
        || warn "could not back up $f (continuing carefully)"
}

write_if_changed() {
    local file="$1" tmp="$2"
    if cmp -s "$file" "$tmp"; then
        rm -f "$tmp"
        say "unchanged: $file"
        return 0
    fi
    backup_file "$file"
    if ! cat "$tmp" > "$file"; then
        warn "could not write $file (left unchanged)"
        rm -f "$tmp"
        return 1
    fi
    rm -f "$tmp"
    MODIFIED=1
    say "updated: $file"
    return 0
}

# Rewrite a whitespace-separated argument string (add/remove TOKEN, once).
rewrite_tokens() {
    local val="$1" mode="$2"
    local -a parts=()
    local t out="" seen=0
    read -ra parts <<< "$val"
    for t in "${parts[@]}"; do
        if [ "$t" = "$TOKEN" ]; then
            seen=1
            [ "$mode" = "remove" ] && continue
        fi
        out="${out:+$out }$t"
    done
    if [ "$mode" = "add" ] && [ "$seen" = "0" ]; then
        out="${out:+$out }$TOKEN"
    fi
    printf '%s' "$out"
}

# Edit a shell-style assignment (GRUB_CMDLINE_LINUX[_DEFAULT]="...") in place.
edit_grub_var() {
    local file="$1" mode="$2" var prefix val q new line tmp
    if grep -q '^GRUB_CMDLINE_LINUX_DEFAULT=' "$file"; then
        var="GRUB_CMDLINE_LINUX_DEFAULT"
    elif grep -q '^GRUB_CMDLINE_LINUX=' "$file"; then
        var="GRUB_CMDLINE_LINUX"
    else
        warn "$file has no GRUB_CMDLINE_LINUX[_DEFAULT] assignment"
        return 1
    fi
    prefix="${var}="
    tmp="$(mktemp)" || return 1
    while IFS= read -r line || [ -n "$line" ]; do
        case "$line" in
            "${prefix}"*)
                val="${line#"$prefix"}"
                q=""
                case "$val" in
                    \"*\") q='"' ; val="${val#\"}" ; val="${val%\"}" ;;
                    \'*\') q="'" ; val="${val#\'}" ; val="${val%\'}" ;;
                esac
                new="$(rewrite_tokens "$val" "$mode")"
                line="${prefix}${q}${new}${q}"
                ;;
        esac
        printf '%s\n' "$line" >> "$tmp"
    done < "$file"
    write_if_changed "$file" "$tmp"
}

# Edit an "options ..." line in a systemd-boot loader entry.
edit_options_line() {
    local file="$1" mode="$2" line rest new tmp
    tmp="$(mktemp)" || return 1
    while IFS= read -r line || [ -n "$line" ]; do
        case "$line" in
            options\ *)
                rest="${line#options }"
                new="$(rewrite_tokens "$rest" "$mode")"
                line="options ${new}"
                ;;
        esac
        printf '%s\n' "$line" >> "$tmp"
    done < "$file"
    write_if_changed "$file" "$tmp"
}

# Edit a plain command-line file (/etc/kernel/cmdline).
edit_plain_cmdline() {
    local file="$1" mode="$2" line new tmp
    tmp="$(mktemp)" || return 1
    while IFS= read -r line || [ -n "$line" ]; do
        new="$(rewrite_tokens "$line" "$mode")"
        printf '%s\n' "$new" >> "$tmp"
    done < "$file"
    write_if_changed "$file" "$tmp"
}

regenerate_grub() {
    if have update-grub; then
        say "regenerating GRUB config: update-grub"
        update-grub || warn "update-grub failed - regenerate the GRUB config manually"
    elif have grub2-mkconfig; then
        say "regenerating GRUB config: grub2-mkconfig -o /boot/grub2/grub.cfg"
        grub2-mkconfig -o /boot/grub2/grub.cfg \
            || warn "grub2-mkconfig failed - regenerate the GRUB config manually"
    elif have grub-mkconfig; then
        say "regenerating GRUB config: grub-mkconfig -o /boot/grub/grub.cfg"
        grub-mkconfig -o /boot/grub/grub.cfg \
            || warn "grub-mkconfig failed - regenerate the GRUB config manually"
    else
        warn "no update-grub / grub-mkconfig found - regenerate the GRUB config manually"
    fi
    if compgen -G '/etc/default/grub.d/*.cfg' >/dev/null 2>&1; then
        warn "GRUB drop-ins exist under /etc/default/grub.d - verify they do not override GRUB_CMDLINE_LINUX_DEFAULT"
    fi
}

sd_boot_dirs() {
    local d
    for d in /boot/loader/entries /boot/efi/loader/entries /efi/loader/entries; do
        [ -d "$d" ] && printf '%s\n' "$d"
    done
}

has_sd_boot_entries() {
    local d
    for d in $(sd_boot_dirs); do
        compgen -G "$d/*.conf" >/dev/null 2>&1 && return 0
    done
    return 1
}

edit_grubby() {
    local mode="$1"
    have grubby || return 1
    if [ "$mode" = "add" ]; then
        say "grubby detected - adding ${TOKEN} to all kernel entries"
        grubby --update-kernel=ALL --args="${TOKEN}" || {
            warn "grubby --update-kernel=ALL --args failed"
            return 1
        }
    else
        say "grubby detected - removing ${TOKEN} from all kernel entries"
        grubby --update-kernel=ALL --remove-args="${TOKEN}" || {
            warn "grubby --update-kernel=ALL --remove-args failed"
            return 1
        }
    fi
    MODIFIED=1
    return 0
}

apply_bootloader() {
    local mode="$1" did=0 d f
    if have grubby; then
        edit_grubby "$mode" && did=1
    elif [ -f /etc/default/grub ]; then
        say "== GRUB (/etc/default/grub) =="
        if edit_grub_var /etc/default/grub "$mode"; then
            did=1
            regenerate_grub
        fi
    fi
    if has_sd_boot_entries; then
        say "== systemd-boot entries =="
        for d in $(sd_boot_dirs); do
            for f in "$d"/*.conf; do
                [ -f "$f" ] || continue
                edit_options_line "$f" "$mode" && did=1
            done
        done
    fi
    if [ -f /etc/kernel/cmdline ]; then
        say "== /etc/kernel/cmdline =="
        edit_plain_cmdline /etc/kernel/cmdline "$mode" && did=1
    fi
    return $((did == 0))
}

status() {
    local cfg
    say "== iomem=relaxed status =="
    say "kernel cmdline: $(cat /proc/cmdline 2>/dev/null || echo '<unreadable>')"
    if cmdline_has_token; then
        say "live cmdline: ${TOKEN} PRESENT"
    else
        say "live cmdline: ${TOKEN} absent"
    fi
    cfg="$(kernel_config_lines)"
    if [ -n "$cfg" ]; then
        say "kernel config:"
        printf '%s\n' "$cfg" | sed 's/^/  /'
    else
        say "kernel config: /boot/config-$(uname -r) not readable (cannot tell whether CONFIG_IO_STRICT_DEVMEM=y)"
    fi
    say "bootloader candidates:"
    if have grubby; then say "  grubby: yes"; else say "  grubby: no"; fi
    if [ -f /etc/default/grub ]; then
        say "  /etc/default/grub: yes ($(grep -E '^GRUB_CMDLINE_LINUX(_DEFAULT)?=' /etc/default/grub | tr '\n' ';' )) "
    else
        say "  /etc/default/grub: no"
    fi
    if has_sd_boot_entries; then
        say "  systemd-boot entries: $(sd_boot_dirs | tr '\n' ' ')"
    else
        say "  systemd-boot entries: no"
    fi
    if [ -f /etc/kernel/cmdline ]; then
        say "  /etc/kernel/cmdline: yes ($(tr '\n' ' ' < /etc/kernel/cmdline))"
    else
        say "  /etc/kernel/cmdline: no"
    fi
    say "configured token occurrences:"
    local found=0 f
    for f in /etc/default/grub /etc/kernel/cmdline; do
        [ -f "$f" ] || continue
        if grep -qE "(^|[[:space:]\"'])${TOKEN}([[:space:]\"']|$)" "$f" 2>/dev/null; then
            say "  $f"
            found=1
        fi
    done
    local d
    for d in $(sd_boot_dirs); do
        for f in "$d"/*.conf; do
            [ -f "$f" ] || continue
            if grep -qE "(^|[[:space:]])${TOKEN}([[:space:]]|$)" "$f" 2>/dev/null; then
                say "  $f"
                found=1
            fi
        done
    done
    [ "$found" = "0" ] && say "  (none in the config files checked above)"
    if cmdline_has_token; then
        say "STATE: active on this boot"
    elif [ "$found" = "1" ]; then
        say "STATE: configured but NOT active yet - reboot to apply"
    else
        say "STATE: not configured - run: sudo $0"
    fi
}

do_apply() {
    [ "$(id -u)" = "0" ] || die "need root (sudo) to edit bootloader config; try: sudo $0"
    say "== adding ${TOKEN} to the kernel command line =="
    if ! apply_bootloader add; then
        die "no supported bootloader configuration found (looked for grubby, /etc/default/grub, systemd-boot entries, /etc/kernel/cmdline)"
    fi
    say
    if [ "$MODIFIED" = "1" ]; then
        say "Applied. Reboot is required for iomem=relaxed to take effect:"
        say "  sudo reboot"
        if [ -f /etc/kernel/cmdline ]; then
            say "If this system boots a unified kernel image (UKI), rebuild the image so the updated /etc/kernel/cmdline is embedded."
        fi
    else
        say "No config change was needed (${TOKEN} already configured)."
        if ! cmdline_has_token; then
            say "Reboot to activate it."
        fi
    fi
    say "Verify after reboot: grep -o '${TOKEN}' /proc/cmdline && sudo python3 tools/diag-unlock.py"
    say "Security note: iomem=relaxed relaxes kernel /dev/mem exclusivity checks globally."
    say "Undo with: sudo $0 --revert"
}

do_revert() {
    [ "$(id -u)" = "0" ] || die "need root (sudo) to edit bootloader config; try: sudo $0 --revert"
    say "== removing ${TOKEN} from the kernel command line =="
    if ! apply_bootloader remove; then
        die "no supported bootloader configuration found"
    fi
    say
    if [ "$MODIFIED" = "1" ]; then
        say "Removed. Reboot is required for the change to take effect."
    else
        say "No config change was needed (${TOKEN} was not configured)."
    fi
    say "Undo/restore backups if needed: files matching *.bak.nvuu-iomem.* next to the edited config."
}

if [ "${BASH_SOURCE[0]}" = "$0" ]; then
    case "${1:-}" in
        --check|-c)
            status
            exit 0
            ;;
        --revert|-r)
            do_revert
            ;;
        --help|-h)
            say "usage: sudo $0            add iomem=relaxed to the bootloader kernel cmdline"
            say "       sudo $0 --revert   remove iomem=relaxed again"
            say "       $0 --check         read-only status (no root)"
            say "Edits grubby entries, /etc/default/grub, systemd-boot entries and/or"
            say "/etc/kernel/cmdline, with timestamped backups; never reboots."
            ;;
        "")
            do_apply
            ;;
        *)
            die "unknown argument: $1 (try --help)"
            ;;
    esac
fi
