"""Exercise freestanding kernels and legacy USB boot with no host disks."""
from pathlib import Path
import socket
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
MACHINES = {
    'armv7': ['qemu-system-arm', '-M', 'virt', '-cpu', 'cortex-a15'],
    'arm64': ['qemu-system-aarch64', '-M', 'virt', '-cpu', 'cortex-a72'],
    'riscv64': ['qemu-system-riscv64', '-M', 'virt'],
    'bios': ['qemu-system-i386', '-M', 'pc', '-cpu', 'max'],
}


def framebuffer(tmp):
    # Reserve test pixels in QEMU guest RAM. Read them back through the
    # monitor to verify actual rendering, independently of serial output.
    dtb = tmp / 'virt.dtb'
    subprocess.run(['qemu-system-aarch64', '-M', f'virt,dumpdtb={dtb}',
                    '-cpu', 'cortex-a72', '-display', 'none', '-nic', 'none'], check=True)
    name = '/framebuffer@46000000'
    subprocess.run(['fdtput', '-c', dtb, name], check=True)
    for key, kind, value in [
        ('compatible', 's', 'simple-framebuffer'), ('format', 's', 'x8r8g8b8'),
        ('width', 'i', '800'), ('height', 'i', '600'), ('stride', 'i', '3200'),
        ('reg', 'x', '0 46000000 0 200000'),
    ]:
        subprocess.run(['fdtput', '-t', kind, dtb, name, key, *value.split()], check=True)
    return dtb


def check(arch, tmp):
    cmd = MACHINES[arch] + ['-m', '128', '-nic', 'none', '-display', 'none',
                            '-monitor', 'stdio', '-no-reboot']
    serial = tmp / 'serial'
    if arch == 'bios':
        cmd += ['-drive', 'if=none,id=stick,format=raw,file=target/corvus-usb.img,readonly=on',
                '-device', 'qemu-xhci', '-device', 'usb-storage,drive=stick,bootindex=1']
    else:
        ext = 'elf' if arch == 'riscv64' else 'bin'
        cmd += ['-kernel', f'target/direct/{arch}.{ext}']
    if arch == 'arm64':
        cmd += ['-dtb', framebuffer(tmp)]
    with socket.socket(socket.AF_UNIX) as server:
        server.settimeout(20)
        server.bind(str(serial))
        server.listen(1)
        cmd += ['-serial', f'unix:{serial}']
        vm = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL,
                              cwd=ROOT, text=True)
        try:
            def monitor(command):
                print(command, file=vm.stdin, flush=True)

            with server.accept()[0] as port:
                port.settimeout(15)
                log = bytearray()

                def wait_for(text):
                    while text not in log:
                        data = port.recv(4096)
                        if not data or len(log) > 65536:
                            raise RuntimeError(log[-500:])
                        log.extend(data)

                wait_for(b'CORVUS READY')
                if arch == 'bios':
                    for key in ['a', 'b', 'o', 'u', 't', 'ret']:
                        monitor('sendkey ' + key)
                        time.sleep(.15)
                else:
                    port.sendall(b'about\r')
                wait_for(b'Rust bare metal | ' + arch.encode())
                port.sendall(b'calc 7*8\r')
                wait_for(b'\n56')
                if arch in ('bios', 'arm64'):
                    dump = tmp / 'pixels'
                    region = '0xb8000 4000' if arch == 'bios' else '0x46000000 1920000'
                    monitor(f'pmemsave {region} "{dump}"')
                    for _ in range(100):
                        if dump.exists() and dump.stat().st_size == int(region.split()[1]):
                            break
                        time.sleep(.05)
                    data = dump.read_bytes()
                    if arch == 'bios':
                        assert b'CORVUS READY' in data[::2]
                    else:
                        assert data.count(bytes.fromhex('66d1ffff')) > 100
                print(arch, 'PASS', bytes(log[-160:]))
        finally:
            vm.terminate()
            vm.wait(timeout=10)


if __name__ == '__main__':
    for name in MACHINES:
        with tempfile.TemporaryDirectory() as directory:
            check(name, Path(directory))
