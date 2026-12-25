"""Boot an isolated, read-only ESP. No host device passthrough."""
import pathlib
import subprocess
import sys
import tempfile
import time

def test(marker):
    with tempfile.TemporaryDirectory() as tmp:
        log = pathlib.Path(tmp, 'serial')
        shot = pathlib.Path(tmp, 'screen.ppm')
        cmd = ['qemu-system-x86_64', '-machine', 'q35', '-cpu', 'max',
               '-drive', 'if=pflash,readonly=on,format=raw,file=/usr/share/OVMF/OVMF_CODE_4M.fd',
               '-drive', 'if=pflash,snapshot=on,format=raw,file=/usr/share/OVMF/OVMF_VARS_4M.fd',
               '-m', '512', '-nic', 'none', '-display', 'none', '-monitor', 'stdio',
               '-serial', f'file:{log}', '-drive', 'format=raw,file=fat:target/esp,readonly=on,if=virtio']
        if "arm" in sys.argv:
            cmd[:9] = ["qemu-system-aarch64", "-machine","virt","-cpu","cortex-a72",
                       "-drive","if=pflash,readonly=on,format=raw,file=/usr/share/AAVMF/AAVMF_CODE.fd",
                       "-drive","if=pflash,snapshot=on,format=raw,file=/usr/share/AAVMF/AAVMF_VARS.fd",
                       "-device","virtio-gpu-pci" if "blt" in sys.argv else "ramfb","-device","qemu-xhci","-device","usb-kbd"]
        elif "usb" in sys.argv:
            cmd[2] += ",i8042=off"
            cmd.extend(["-device", "qemu-xhci", "-device", "usb-kbd"])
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
            wait_for(marker.encode())
            if marker != "PANIC":
                for key in ["a","b","o","u","t","ret"]:
                    print("sendkey",key, file=proc.stdin, flush=True)
                    time.sleep(.2)
                wait_for(b"Rust | UEFI GOP")
            print('screendump', shot, file=proc.stdin, flush=True)
            time.sleep(.5)
            color = bytes.fromhex('ffffff' if marker=='PANIC' else 'ffd166')
            assert shot.read_bytes().count(color) > 80
        finally:
            proc.terminate()
            proc.wait()
            if log.exists():
                print(log.read_bytes()[-1200:])
test(sys.argv[1])
