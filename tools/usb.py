#!/usr/bin/env python3
"""Build a removable UEFI image. Only regular files in target are used."""
from pathlib import Path
import struct
import subprocess
import tempfile
from direct import bios

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / 'target'
IMAGE = TARGET / 'corvus-usb.img'
START = 2048
SECTORS = 131072


def run(*args):
    subprocess.run(args, cwd=ROOT, check=True)


def build():
    boot, kernel = bios()
    loaders = {}
    for arch, suffix in [('x86_64', 'X64'), ('aarch64', 'AA64'), ('i686', 'IA32')]:
        target = arch + '-unknown-uefi'
        run('cargo', 'build', '--locked', '--release', '--target', target)
        loaders[suffix] = TARGET / target / 'release/corvus-os.efi'
    with tempfile.TemporaryDirectory(dir=TARGET) as tmp:
        image = Path(tmp) / 'usb.img'
        with image.open('xb') as f:
            # One MBR EFI System Partition, aligned to 1 MiB. LBA addressing.
            f.write(boot)
            f.seek(512)
            f.write(kernel)
            f.seek(446)
            f.write(struct.pack('<B3sB3sII', 0x80, bytes.fromhex('202100'), 0xef,
                                bytes.fromhex('feffff'), START, SECTORS))
            f.seek(510)
            f.write(b'\x55\xaa')
            f.truncate((START + SECTORS) * 512)
        volume = f'{image}@@{START * 512}'
        run('mformat', '-i', volume, '-F', '-H', str(START), '-T', str(SECTORS),
            '-v', 'CORVUS', '::')
        run('mmd', '-i', volume, '::/EFI', '::/EFI/BOOT')
        for suffix, loader in loaders.items():
            run('mcopy', '-i', volume, loader, f'::/EFI/BOOT/BOOT{suffix}.EFI')
        image.replace(IMAGE)
    print(IMAGE)


if __name__ == '__main__':
    build()
