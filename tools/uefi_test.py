"""Boot the finished USB image read-only. No host device passthrough."""
import pathlib
import subprocess
import sys
import tempfile
import time


def test(arch, keyboard, storage=False, blt=False, fault=False):
    marker = "PANIC" if fault else "CORVUS READY"
    with tempfile.TemporaryDirectory() as tmp:
        log = pathlib.Path(tmp, 'serial')
        shot = pathlib.Path(tmp, 'screen.ppm')
        if arch == "aarch64":
            code = '/usr/share/AAVMF/AAVMF_CODE.fd'
            nvram = '/usr/share/AAVMF/AAVMF_VARS.fd'
            machine, cpu = 'virt', 'cortex-a72'
        else:
            prefix = '/usr/share/OVMF/OVMF32' if arch == 'i386' else '/usr/share/OVMF/OVMF'
            code = prefix + '_CODE_4M.fd'
            nvram = prefix + '_VARS_4M.fd'
            machine = 'q35,i8042=off' if keyboard == 'usb' else 'q35'
            cpu = 'max'
        cmd = [f'qemu-system-{arch}', '-machine', machine, '-cpu', cpu,
               '-drive', f'if=pflash,readonly=on,format=raw,file={code}',
               '-drive', f'if=pflash,snapshot=on,format=raw,file={nvram}',
               '-m', '512', '-nic', 'none', '-display', 'none', '-monitor', 'stdio',
               '-serial', f'file:{log}', '-device', 'qemu-xhci']
        if fault:
            cmd.extend(['-drive', 'format=raw,file=fat:target/fault,readonly=on,if=virtio'])
        else:
            cmd.extend(['-drive', 'if=none,id=stick,format=raw,file=target/corvus-usb.img,readonly=on',
                        '-device', 'usb-storage,drive=stick'])
        if arch == "aarch64":
            cmd.extend(['-device', 'virtio-gpu-pci' if blt else 'ramfb'])
        elif keyboard == "ps2" and not fault:
            cmd.extend(["-vga", "none", "-device", "VGA,xres=1920,yres=1080"])
        if keyboard == 'usb':
            cmd.extend(['-device', 'usb-kbd'])
        if storage:
            for name, device in [('nv','nvme,serial=CORVUS'),('ata','ide-hd,bus=ide.0')]:
                disk = pathlib.Path(tmp,name)
                with disk.open('wb') as file:
                    file.write(b'CORVUS-QEMU-TEST')
                    file.truncate(16*1024*1024)
                cmd.extend(['-drive', f'if=none,id={name},file={disk},format=raw,snapshot=on',
                            '-device',f'{device},drive={name}'])
        proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, text=True)
        try:
            def wait_for(line):
                for _ in range(600):
                    if log.exists() and marker != "PANIC" and b"PANIC" in log.read_bytes(): break
                    if log.exists() and line in log.read_bytes():
                        return
                    if proc.poll() is not None:
                        break
                    time.sleep(.1)
                raise RuntimeError(line)
            wait_for(marker.encode()+b"\n")
            if storage:
                for line in (b"ACPI XSDT", b"MCFG", b" AHCI", b" NVMe", b"NVMe read LBA0 OK", b"SATA read LBA0 OK"):
                    assert line in log.read_bytes(), line
                assert log.read_bytes().count(b"fixture OK") == 2
            if marker != "PANIC":
                for key in ["a","b","o","u","t","ret"]:
                    print("sendkey",key, file=proc.stdin, flush=True)
                    time.sleep(.2)
                wait_for(b"Rust | UEFI GOP")
            print('screendump', shot, file=proc.stdin, flush=True)
            time.sleep(1)
            color = bytes.fromhex('ffffff' if marker=='PANIC' else 'ffd166')
            print("GOP", shot.read_bytes().splitlines()[1])
            assert shot.read_bytes().count(color) > 80
        finally:
            proc.terminate()
            proc.wait()
            if log.exists():
                print(log.read_bytes()[-1200:])

if __name__ == '__main__':
    cases = {
        'ia32': ('i386', 'usb'),
        'ps2': ('x86_64', 'ps2'),
        'usb': ('x86_64', 'usb', True),
        'arm': ('aarch64', 'usb'),
        'blt': ('aarch64', 'usb', False, True),
        'fault': ('x86_64', 'ps2', False, False, True),
    }
    for case in sys.argv[1:] or ['ia32', 'ps2', 'usb', 'arm', 'blt']:
        test(*cases[case])
