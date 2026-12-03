"""Boot QEMU through the real bridge and keyboard-select a live top-15 process.

    python3 tools/prove_nest.py QEMULauncher
"""
import argparse
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

from proof_image import png
from prove_pointer import KERNEL, PROOF, PROMPT, ROOT, Qmp, read_until

FOOTER = b"Esc/q back\r\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("process", help="executable name currently in the host's top 15 by CPU")
    parser.add_argument("--expect-guess", action="store_true", help="require a real local model answer")
    parser.add_argument("--ask", action="store_true", help="exercise the explicit Ask dio action")
    parser.add_argument("--flock", action="store_true", help="verify the VM reflection and film two Konami frames")
    args = parser.parse_args()
    name = args.process.encode("ascii")
    subprocess.run(["cargo", "build", "--release"], cwd=ROOT, check=True)
    PROOF.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as directory:
        sock = str(Path(directory) / "qmp.sock")
        vm = subprocess.Popen([sys.executable, str(ROOT/"tools/diogenes_bridge.py"), "--",
                               str(ROOT/"tools/qemu.sh"), str(KERNEL), "-qmp", f"unix:{sock},server=on,wait=off"],
                              env={**os.environ, "CORVUS_DISPLAY":"none", "CORVUS_DIO":"0"},
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0)
        try:
            qmp = Qmp(sock)
            read_until(vm.stdout, PROMPT)
            vm.stdin.write(b"nest\r")
            page = read_until(vm.stdout, FOOTER)
            if b"Corvus + host" not in page:
                page = read_until(vm.stdout, FOOTER)
            for _ in range(21):
                if b"> " + name + b"  " in page:
                    break
                vm.stdin.write(b"\x1b[B")
                page = read_until(vm.stdout, FOOTER)
            else:
                raise AssertionError("process absent from this live snapshot")
            vm.stdin.write(b"\r")
            detail = read_until(vm.stdout, FOOTER)
            assert name+b"\r\nWHAT  " in detail and b"\r\nWHY   " in detail and b"\r\nSTOP  " in detail
            if args.expect_guess:
                if b"(AI guess)" not in detail:
                    detail = read_until(vm.stdout, FOOTER, timeout=48)
                assert b"(AI guess)" in detail
            screenshot = PROOF / "nest-live.ppm"
            qmp.call("screendump", filename=str(screenshot))
            screenshot.with_suffix(".png").write_bytes(png(screenshot))
            print(detail[detail.index(name+b"\r\nWHAT"):].decode().strip())
            if args.ask:
                vm.stdin.write(b"\r")
                answer = read_until(vm.stdout, FOOTER)
                if b"Asking dio locally..." in answer and answer.count(b" /  Ask dio") == 1:
                    answer += read_until(vm.stdout, FOOTER, timeout=48)
                final = answer.split(b" /  Ask dio\r\n")[-1].splitlines()[0].strip()
                assert final and final not in (b"Dio is offline.", b"Asking dio locally...")
                print("PASS: explicit Ask dio returned a local answer")
                vm.stdin.write(b"q")
                read_until(vm.stdout, FOOTER)
            if args.flock:
                assert b"That's me. You're looking at the machine" in detail
                vm.stdin.write(b"\x1b[A"*2 + b"\x1b[B"*2 + b"\x1b[D\x1b[C"*2 + b"ba")
                flock = read_until(vm.stdout, FOOTER)
                assert flock.count(b"(o)> ") == 8 and b"MURDER MODE" in flock
                time.sleep(0.45)
                first = PROOF / "nest-flock.ppm"
                qmp.call("screendump", filename=str(first))
                first.with_suffix(".png").write_bytes(png(first))
                time.sleep(0.3)
                second = PROOF / "nest-flock-next.ppm"
                qmp.call("screendump", filename=str(second))
                assert first.read_bytes() != second.read_bytes(), "flock must move"
                print("MURDER MODE — 8 crows; two distinct ramfb frames")
            vm.stdin.write((b"q" if args.flock else b"qq") + b"calc 6*7\r")
            reply = read_until(vm.stdout, PROMPT)
            if b"42\r\n" not in reply:
                reply += read_until(vm.stdout, PROMPT)
            assert b"42\r\n" in reply
            print("PASS: live ps snapshot -> arrow keys -> detail -> serial calc 42")
        finally:
            vm.stdin.close()
            vm.wait(timeout=10)


if __name__ == "__main__":
    main()
