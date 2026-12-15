#!/usr/bin/env python3
"""QEMU/OVMF smoke for the preserve-log arm (2026-12-10).

Two consecutive boots of the default (read-only) loader on one FAT32 image:

  run 1: a pre-seeded \\loader.log (sentinel content) must be renamed to
         \\loader-YYYYMMDD-HHMM.log, and the fresh \\loader.log must start
         with a "PRESERVE-LOG: previous log renamed ..." line.
  run 2: run 1's \\loader.log must be renamed too (same-minute collision
         exercises the HHMMSS retry), and run 1's preserved file must still
         hold the sentinel.

The image is read back with mtools after QEMU exits (guest and host never
touch it at the same time). This validates the EDK2 FAT rename path - the
same driver family as the bench firmware - before the stick round.

Usage: python harness.py [seconds-per-run]   (default 80)
"""
import os, shutil, subprocess, sys, glob

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(
    os.path.abspath(__file__)))))
QEMU_DIR = os.path.join(REPO, 'sim', 'qemu')
USBROOT = os.path.join(QEMU_DIR, 'preserve-usbroot')
IMG = os.path.join(QEMU_DIR, 'preserve.img')
RUN = os.path.join(QEMU_DIR, 'preserve-run')
LOADER = os.path.join(REPO, 'target', 'x86_64-unknown-uefi', 'release', 'loader.efi')
OVMF = os.path.join(QEMU_DIR, 'edk2-x86_64-code.fd')
QEMU = r'C:\Program Files\QEMU\qemu-system-x86_64.exe'
SENTINEL = 'OLD-BOOT-LOG-SENTINEL 2026-12-09 23:59\r\n'


def wsl(cmd):
    wslrepo = REPO.replace('D:', '/mnt/d').replace('\\', '/')
    p = cmd.replace(REPO, wslrepo).replace('\\', '/')
    r = subprocess.run(['wsl', '-e', 'sh', '-c', p], capture_output=True, text=True)
    if r.returncode != 0:
        print(r.stdout)
        print(r.stderr)
    return r


def stage():
    shutil.rmtree(USBROOT, ignore_errors=True)
    os.makedirs(os.path.join(USBROOT, 'EFI', 'BOOT'))
    shutil.copy(LOADER, os.path.join(USBROOT, 'EFI', 'BOOT', 'BOOTX64.EFI'))
    with open(os.path.join(USBROOT, 'startup.nsh'), 'w', newline='\r\n') as f:
        f.write('FS0:\\EFI\\BOOT\\BOOTX64.EFI\r\n')
    if 'nopreserve' not in sys.argv:
        open(os.path.join(USBROOT, 'tx-preserve-log.txt'), 'w').close()
    # Optional issue-#122 create-commit ablation (level 2). Note: on OVMF
    # this marker alone makes open_fresh_log fail (pre-existing, present
    # without preserve too), so it is NOT the default and is only staged
    # with the literal "commit" argument.
    if 'commit' in sys.argv:
        open(os.path.join(USBROOT, 'tx-log-commit.txt'), 'w').close()
    with open(os.path.join(USBROOT, 'loader.log'), 'w', newline='') as f:
        f.write(SENTINEL)


def build_image():
    img = IMG.replace('D:', '/mnt/d').replace('\\', '/')
    root = USBROOT.replace('D:', '/mnt/d').replace('\\', '/')
    r = wsl('dd if=/dev/zero of=%s bs=1M count=64 status=none && mkfs.vfat -F 32 -n PRESERVELOG %s'
            % (img, img))
    assert r.returncode == 0, 'mkfs failed'
    r = wsl('cd %s && mcopy -s -n -i %s * ::/' % (root, img))
    assert r.returncode == 0, 'mcopy failed: ' + r.stderr


def run_qemu(seconds, logname):
    os.makedirs(RUN, exist_ok=True)
    serial = os.path.join(RUN, logname)
    args = [
        QEMU, '-machine', 'q35', '-m', '512', '-net', 'none',
        '-serial', 'stdio',
        '-drive', 'if=pflash,format=raw,readonly=on,file=' + OVMF,
        '-drive', 'if=none,id=usbstick,format=raw,file=' + IMG,
        '-device', 'qemu-xhci,id=xhci',
        '-device', 'usb-storage,bus=xhci.0,drive=usbstick',
    ]
    print('QEMU %s (timeout %ss)' % (logname, seconds))
    with open(serial, 'wb') as out:
        p = subprocess.Popen(args, stdout=out, stderr=subprocess.STDOUT,
                             stdin=subprocess.DEVNULL,
                             creationflags=subprocess.CREATE_NEW_PROCESS_GROUP)
        try:
            p.wait(timeout=seconds)
            print('  exited rc=%s' % p.returncode)
        except subprocess.TimeoutExpired:
            print('  timeout - killing')
            p.kill()
            p.wait()
    return serial


def extract(tag):
    outdir = os.path.join(RUN, 'extract-' + tag)
    shutil.rmtree(outdir, ignore_errors=True)
    os.makedirs(outdir)
    img = IMG.replace('D:', '/mnt/d').replace('\\', '/')
    dst = outdir.replace('D:', '/mnt/d').replace('\\', '/')
    wsl('mdir -i %s ::/ >/dev/null 2>&1; mcopy -n -i %s ::/*.log %s/ 2>/dev/null; ls -la %s'
        % (img, img, dst, dst))
    return outdir


def show(serial, outdir):
    print('\n-- serial PRESERVE-LOG lines (%s) --' % os.path.basename(serial))
    with open(serial, 'r', errors='replace') as f:
        for line in f:
            if 'PRESERVE-LOG' in line or 'log file' in line:
                print(' ', line.rstrip())
    print('-- image \\*.log after boot --')
    for path in sorted(glob.glob(os.path.join(outdir, '*.log'))):
        data = open(path, 'rb').read()
        head = data[:200].decode('utf-8', 'replace').replace('\r', '')
        print('  %s (%d bytes): %s' % (os.path.basename(path), len(data),
                                       head.splitlines()[0] if head.splitlines() else ''))


if __name__ == '__main__':
    secs = int(sys.argv[1]) if len(sys.argv) > 1 else 80
    stage()
    build_image()
    s1 = run_qemu(secs, 'serial-run1.log')
    e1 = extract('run1')
    show(s1, e1)
    # Second boot on the same image: run 1's fresh loader.log must be moved
    # aside (same-minute collision -> HHMMSS retry), sentinel file untouched.
    s2 = run_qemu(secs, 'serial-run2.log')
    e2 = extract('run2')
    show(s2, e2)
