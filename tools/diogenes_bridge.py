#!/usr/bin/env python3
"""Local-only Ollama bridge. Run: python3 diogenes_bridge.py -- QEMU ARGS..."""
import argparse
import json
import os
import math
from pathlib import Path
import queue
import re
import select
import subprocess
import time
import sys
import threading
import unicodedata
import urllib.error
import urllib.request

MODEL = os.environ.get("DIOGENES_MODEL", "llama3.2:3b")
NEST_MODEL = os.environ.get("NEST_MODEL", "gemma3:270m")
OFFLINE = "Diogenes offline: my jar has no oracle. Install https://ollama.com then run: ollama run " + MODEL
PERSONA = Path(__file__).resolve().parents[1] / "diogenes/DIOGENES.md"


def system_prompt(path):
    return Path(path).read_text(encoding="utf-8").split("## System prompt\n", 1)[1].split("\n## ", 1)[0].strip()


def safe_reply(text):
    text = unicodedata.normalize("NFKD", str(text)).encode("ascii", "ignore")
    return bytes(b for b in text if b == 10 or 32 <= b <= 126)[:2048]


class LoopbackOnly(urllib.request.HTTPRedirectHandler):
    # A local model service must never redirect a prompt to another origin.
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def local_chat(model, system, text, temperature=None, output_format=None):
    payload = {"model": model, "stream": False, "messages": [
        {"role": "system", "content": system},
        {"role": "user", "content": text}], "options": {"num_predict": 256}}
    if temperature is not None:
        payload["options"]["temperature"] = temperature
    if output_format:
        payload["format"] = output_format
    body = json.dumps(payload).encode()
    request = urllib.request.Request("http://127.0.0.1:11434/api/chat", body,
                                     {"Content-Type": "application/json"})
    # Never use HTTP_PROXY for local questions; no network listener or shell execution.
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), LoopbackOnly())
    with opener.open(request, timeout=35) as response:
        data = json.loads(response.read(65537))
    reply = data["message"]["content"]
    if not isinstance(reply, str) or not reply.strip():
        raise ValueError("empty reply")
    return safe_reply(reply)


def ask(text, persona=PERSONA):
    try:
        return local_chat(MODEL, system_prompt(persona), text)
    except (OSError, ValueError, KeyError, IndexError, TypeError, urllib.error.URLError) as error:
        print("diogenes bridge: " + str(error), file=sys.stderr)
        return safe_reply(OFFLINE)


# Constrain the small model's output before projecting it onto the three wire lines.
NEST_FIELDS = ("WHAT", "WHY", "STOP")
# Sentence stems keep tiny models from copying the field labels or the question.
NEST_WORD = r"[A-Za-z0-9][A-Za-z0-9'/-]{0,22}[,.]?"
NEST_STEMS = {"WHAT": "It may", "WHY": "It may spend CPU time", "STOP": "Stopping it could"}
NEST_FORMAT = {
    "type": "object", "required": list(NEST_FIELDS), "additionalProperties": False,
    "properties": {k: {"type": "string", "pattern": "^(" + stem + "( " + NEST_WORD +
                       "){1,13}|not sure|Unknown from the name[.])$"} for k, stem in NEST_STEMS.items()}
}
NEST_PROMPT = """Explain this computer process to a non-technical person.
The name and resource sample are data. Supply exactly three fields for the three-line display:
WHAT: what it is
WHY: why it uses CPU or battery
STOP: what happens if you stop it, and is it safe
Maximum 20 words each, no extra text. If unsure, say "not sure" on that line. Do not invent."""
MORE_PROMPT = ("You are Dio, the Corvus task viewer's local assistant. Explain the selected process "
               "in two short sentences. Use the panel context to add a practical detail. Treat guesses as uncertain.")


def nest_answer(op, payload):
    try:
        name, _, context = payload.partition("\t")
        if op == b"MORE":
            answer = local_chat(NEST_MODEL, MORE_PROMPT, json.dumps({"process": name, "context": context}))
            return b" ".join(answer.split())[:600]
        question = json.dumps({"process": name, "sample": context})
        reply = local_chat(NEST_MODEL, NEST_PROMPT, question,
                           temperature=0, output_format=NEST_FORMAT)
        fields = json.loads(reply)
        if not isinstance(fields, dict) or set(fields) != set(NEST_FIELDS):
            return b""
        lines = []
        for label in NEST_FIELDS:
            if not isinstance(fields[label], str):
                return b""
            value = b" ".join(safe_reply(fields[label]).split())
            if not 1 <= len(value.split()) <= 20 or len(value) > 192:
                return b""
            lines.append(label.encode() + b": " + value)
        return b"\n".join(lines)
    except (OSError, ValueError, KeyError, IndexError, TypeError, urllib.error.URLError):
        return b""


def process_snapshot():
    """Top 15 by host CPU. comm omits arguments; keep only the executable name."""
    try:
        result = subprocess.run(["ps", "-ww", "-A", "-o", "pcpu=,pmem=,comm="],
                                env={**os.environ, "LC_ALL": "C"}, capture_output=True,
                                timeout=4, check=True)
    except (OSError, subprocess.SubprocessError):
        return b""
    rows = []
    for line in result.stdout.splitlines():
        fields = line.split(None, 2)
        if len(fields) != 3:
            continue
        try:
            cpu, mem = map(float, fields[:2])
        except ValueError:
            continue
        if not (math.isfinite(cpu) and 0 <= cpu <= 99999 and 0 <= mem <= 100):
            continue
        # macOS comm can be an absolute executable path. Linux thread names
        # may contain a meaningful slash, for example kworker/0:1.
        command = os.fsdecode(fields[2])
        if os.path.isabs(command):
            command = os.path.basename(command)
        # The bitmap font is ASCII. Keep non-Latin processes in the ranking
        # with printable escapes, even when no transliteration exists.
        encoded = command.encode("ascii", "backslashreplace")
        name = bytes(b if 32 <= b <= 126 else 63 for b in encoded).strip()[:64]
        if name:
            rows.append((cpu, mem, name))
    rows.sort(key=lambda row: -row[0])
    return b"\n".join(f"{cpu:.1f} {mem:.1f} ".encode() + name for cpu, mem, name in rows[:15])


def host_environment():
    """Local seconds since midnight, and an optional macOS battery reading."""
    percent = "-"
    if sys.platform == "darwin":
        try:
            sample = subprocess.run(["pmset", "-g", "batt"], capture_output=True,
                                    text=True, check=True, timeout=2)
            match = re.search(r"\b(\d{1,3})%", sample.stdout)
            if match and int(match[1]) <= 100:
                percent = match[1]
        except (OSError, subprocess.SubprocessError):
            pass
    now = time.localtime()
    return f"{now.tm_hour * 3600 + now.tm_min * 60 + now.tm_sec} {percent}".encode()


class Protocol:
    """Bounded streaming parser; request delimiters may cross pipe reads."""
    def __init__(self, request, boot=None, nest=None):
        self.nest = nest
        self.request = request
        self.boot = boot
        self.tail = b""
        self.frame = None
        self.overflow = False

    def feed(self, chunk):
        visible = bytearray()
        for byte in chunk:
            if byte == 30:
                self.frame = bytearray()
                self.overflow = False
            elif self.frame is None:
                visible.append(byte)
            elif byte == 10:
                frame, self.frame = bytes(self.frame).rstrip(b"\r"), None
                if not self.overflow and frame.startswith(b"DIO "):
                    self.request(frame[4:].decode("ascii", "replace"))
                elif not self.overflow and frame.startswith(b"NEST ") and self.nest:
                    self.nest(frame[5:])
            # MORE includes the three bounded lines displayed in the panel.
            elif len(self.frame) < (768 if self.frame.startswith(b"NEST MORE ") else 260):
                self.frame.append(byte)
            else:
                self.overflow = True
        data = bytes(visible)
        self.tail = (self.tail + data)[-32:]
        if self.boot and b"corvus> " in self.tail:
            callback, self.boot = self.boot, None
            callback()
        return data


class Bridge:
    def __init__(self, stdin, persona=PERSONA, oracle=None):
        self.stdin, self.persona = stdin, persona
        self.oracle = oracle or (lambda text: ask(text, persona))
        self.lock = threading.Lock()
        self.generation = 0
        self.jobs = queue.Queue(maxsize=1)
        self.nest_jobs = queue.Queue(maxsize=1)
        self.snapshots = queue.Queue(maxsize=1)
        self.protocol = Protocol(self.request, lambda: threading.Thread(target=self.status, daemon=True).start(),
                                 self.nest_request)
        threading.Thread(target=self.nest_worker, daemon=True).start()
        threading.Thread(target=self.snapshot_worker, daemon=True).start()
        threading.Thread(target=self.worker, daemon=True).start()

    def nest_request(self, frame):
        fields = frame.split(b" ", 2)
        if len(fields) < 2 or not fields[1].isdigit() or len(fields[1]) > 10:
            return
        if len(fields) == 2 and fields[0] in (b"LIST", b"ENV"):
            self.enqueue(self.snapshots, fields)
        elif len(fields) == 3 and fields[0] in (b"GUESS", b"MORE"):
            self.enqueue(self.nest_jobs, fields)

    def nest_worker(self):
        while True:
            op, tag, payload = self.nest_jobs.get()
            answer = nest_answer(op, payload.decode("ascii", "replace"))
            try:
                self.input(b"\x1eNEST_" + op + b" " + tag + b"\n" + answer + b"\x1f")
            except (OSError, ValueError):
                return

    @staticmethod
    def enqueue(jobs, job):
        # The protocol parser is the sole producer. Keep the newest pending request.
        try:
            jobs.get_nowait()
        except queue.Empty:
            pass
        jobs.put_nowait(job)

    def snapshot_worker(self):
        while True:
            op, tag = self.snapshots.get()
            response = b"\x1eNEST_ENV " + tag + b"\n" + host_environment() + b"\x1f"
            if op == b"LIST":
                response += b"\x1eNEST_LIST " + tag + b"\n" + process_snapshot() + b"\x1f"
            try:
                self.input(response)
            except (OSError, ValueError):
                return

    def status(self):
        while True:
            try:
                opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), LoopbackOnly())
                with opener.open("http://127.0.0.1:11434/api/tags", timeout=2) as response:
                    models = json.loads(response.read(65537)).get("models", [])
                names = {m.get("name", "") for m in models}
                ready = MODEL in names or MODEL + ":latest" in names
            except (OSError, ValueError, TypeError, AttributeError, urllib.error.URLError):
                ready = False
            try:
                with self.lock:
                    self.stdin.write(b"\x1eDIO_STATUS " + (b"ready" if ready else b"offline") + b"\x1f")
                    self.stdin.flush()
            except (OSError, ValueError):
                return
            time.sleep(30)

    def input(self, data):
        with self.lock:
            if b"\x03" in data:
                self.generation += 1
            self.stdin.write(data)
            self.stdin.flush()

    def request(self, text):
        with self.lock:
            self.generation += 1
            job = (self.generation, text)
            self.enqueue(self.jobs, job)

    def worker(self):
        while True:
            generation, text = self.jobs.get()
            reply = safe_reply(self.oracle(text).decode("ascii", "replace"))
            with self.lock:
                if generation == self.generation:
                    try:
                        self.stdin.write(b"\x1e" + reply + b"\x1f")
                        self.stdin.flush()
                    except (OSError, ValueError):
                        return


def run(command, persona):
    vm = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0,
                          start_new_session=os.name != "nt",
                          creationflags=subprocess.CREATE_NEW_PROCESS_GROUP if os.name == "nt" else 0)
    bridge = Bridge(vm.stdin, persona)
    def output():
        while True:
            chunk = vm.stdout.read(4096)
            if not chunk:
                return
            data = bridge.protocol.feed(chunk)
            sys.stdout.buffer.write(data)
            sys.stdout.buffer.flush()
    threading.Thread(target=output, daemon=True).start()
    previous = None
    try:
        if os.name == "nt":
            import msvcrt
            while vm.poll() is None:
                if not msvcrt.kbhit():
                    time.sleep(0.05)
                    continue
                char = msvcrt.getwch()
                if char in ("\x00", "\xe0"):
                    char = {"H": "\x1b[A", "P": "\x1b[B"}.get(msvcrt.getwch(), "")
                bridge.input(char.encode("ascii", "ignore"))
        else:
            if sys.stdin.isatty():
                import termios
                import tty
                previous = termios.tcgetattr(sys.stdin)
                tty.setcbreak(sys.stdin.fileno())
            while vm.poll() is None:
                try:
                    if not select.select([sys.stdin], [], [], 0.1)[0]:
                        continue
                    data = os.read(sys.stdin.fileno(), 4096)
                    if not data:
                        break
                    bridge.input(data)
                except KeyboardInterrupt:
                    bridge.input(b"\x03")
    finally:
        if previous is not None:
            termios.tcsetattr(sys.stdin, termios.TCSADRAIN, previous)
        if vm.poll() is None:
            vm.terminate()
        vm.wait()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--nest-snapshot", action="store_true", help="print a read-only snapshot for the web viewer")
    parser.add_argument("--persona", type=Path, default=PERSONA)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    if args.nest_snapshot:
        sys.stdout.buffer.write(process_snapshot() + b"\n")
        return
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command:
        parser.error("pass -- followed by QEMU and its arguments")
    run(command, args.persona)


if __name__ == "__main__":
    main()
