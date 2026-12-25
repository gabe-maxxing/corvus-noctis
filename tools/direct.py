"""Build freestanding kernels. All writes stay under target/."""
from pathlib import Path
import subprocess
import shutil
import os

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / 'target' / 'direct'


def build(arch, target, base, extra=()):
    OUT.mkdir(parents=True, exist_ok=True)
    flags = ['-C', 'link-arg=-Tsrc/direct.ld', '-C', f'link-arg=--defsym=BASE={base}', *extra]
    env = dict(os.environ, CORVUS_DIRECT_PLATFORM=arch,
               CARGO_ENCODED_RUSTFLAGS='\x1f'.join(flags))
    subprocess.run(['cargo', 'build', '--locked', '--target-dir', ROOT / 'target/direct-build', '--release', '--features', 'direct',
                    '--target', target], cwd=ROOT, env=env, check=True)
    elf = ROOT / 'target/direct-build' / target / 'release' / 'corvus-os'
    shutil.copyfile(elf, OUT / (arch + '.elf'))
    sysroot = Path(subprocess.check_output(['rustc', '--print', 'sysroot'], text=True).strip())
    host = subprocess.check_output(['rustc', '-vV'], text=True).split('host: ')[1].splitlines()[0]
    objcopy = sysroot / 'lib/rustlib' / host / 'bin/llvm-objcopy'
    subprocess.run([objcopy, '-O', 'binary', elf, OUT / (arch + '.bin')], check=True)


def bios():
    build('bios', 'i686-unknown-linux-gnu', '0x10000',
          ['-C', 'linker=rust-lld', '-C', 'linker-flavor=ld.lld',
           '-C', 'relocation-model=static', '-C', 'link-arg=-static'])
    kernel = (OUT / 'bios.bin').read_bytes()
    chunks = (len(kernel) + 32767) // 32768
    if not 1 <= chunks <= 12:
        raise ValueError('BIOS kernel too large for low memory')
    boot = OUT / 'mbr.bin'
    subprocess.run(['nasm', '-f', 'bin', f'-DCHUNKS={chunks}', '-o', boot,
                    'src/arch/x86/mbr.asm'], cwd=ROOT, check=True)
    return boot.read_bytes(), kernel


if __name__ == '__main__':
    build('riscv64', 'riscv64imac-unknown-none-elf', '0x80200000')
    build('armv7', 'armv7a-none-eabi', '0x40010000')
    build('arm64', 'aarch64-unknown-none-softfloat', '0',
          ['-C', 'relocation-model=pic', '-C', 'link-arg=-pie', '-C', 'link-arg=--no-dynamic-linker'])
