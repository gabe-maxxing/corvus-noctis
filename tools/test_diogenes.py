import io
import json
import sys
import threading
import unittest
from unittest.mock import patch
import urllib.error
from diogenes_bridge import Bridge, Protocol, ask, safe_reply, system_prompt, PERSONA, process_snapshot, nest_answer


class DiogenesTests(unittest.TestCase):
    def test_split_and_bounded_frames(self):
        questions = []
        p = Protocol(questions.append)
        output = b"".join(p.feed(bytes([b])) for b in b"hello\x1eDIO why?\r\nworld")
        self.assertEqual(output, b"helloworld")
        self.assertEqual(questions, ["why?"])
        p.feed(b"\x1eDIO " + b"x" * 300 + b"\n")
        p.feed(b"\x1ewrong\n")
        self.assertEqual(questions, ["why?"])
        requests = []
        p = Protocol(questions.append, nest=requests.append)
        context = b"MORE 123 helper\t" + b"x" * 576
        p.feed(b"\x1eNEST " + context + b"\n")
        self.assertEqual(requests, [context])

    def test_host_snapshot(self):
        data = b" 30.2 2.1 /Applications/Test App/Test App\ninvalid\n"
        data += " 26.0 0.1 kworker/0:1\n25.0 0.1 工具\n".encode()
        data += b"".join(f"{i}.0 0.1 process {i}\n".encode() for i in range(20))
        with patch("subprocess.run") as run:
            run.return_value.stdout = data
            rows = process_snapshot().splitlines()
            self.assertEqual(len(rows), 15)
            self.assertEqual(rows[:4], [b"30.2 2.1 Test App", b"26.0 0.1 kworker/0:1",
                                        rb"25.0 0.1 \u5de5\u5177", b"19.0 0.1 process 19"])
            self.assertEqual(run.call_args.args[0][-1], "pcpu=,pmem=,comm=")

    @unittest.skipUnless(sys.platform.startswith(("linux", "darwin")), "requires POSIX ps")
    def test_live_ps_snapshot(self):
        rows = process_snapshot().splitlines()
        self.assertTrue(1 <= len(rows) <= 15)
        cpu = [float(row.split(None, 2)[0]) for row in rows]
        self.assertEqual(cpu, sorted(cpu, reverse=True))

    def test_nest_uses_local_model_and_validates_each_line(self):
        valid = {"WHAT":"A worker.", "WHY":"Busy queues.", "STOP":"Jobs pause."}
        with patch("diogenes_bridge.NEST_MODEL", "test:local"), patch("diogenes_bridge.local_chat") as chat:
            chat.return_value = json.dumps(valid).encode()
            self.assertEqual(nest_answer(b"GUESS", "new helper\tCPU 2.9%, memory 1.0%"),
                             b"WHAT: A worker.\nWHY: Busy queues.\nSTOP: Jobs pause.")
            self.assertEqual(chat.call_args.args[0], "test:local")
            self.assertEqual(json.loads(chat.call_args.args[2])["sample"], "CPU 2.9%, memory 1.0%")
            for invalid in [b"junk", b"{}", json.dumps(dict(valid, WHAT="word "*21)).encode()]:
                chat.return_value = invalid
                self.assertEqual(nest_answer(b"GUESS", "new helper"), b"")
            chat.side_effect = OSError("offline")
            self.assertEqual(nest_answer(b"GUESS", "new helper"), b"")

    def test_persona_and_local_request(self):
        self.assertIn("Diogenes of Sinope", system_prompt(PERSONA))
        response = io.BytesIO(json.dumps({"message": {"content": "A plain life."}}).encode())
        with patch("urllib.request.build_opener") as build:
            build.return_value.open.return_value = response
            self.assertEqual(ask("why"), b"A plain life.")
            args, kwargs = build.return_value.open.call_args
            self.assertEqual(args[0].full_url, "http://127.0.0.1:11434/api/chat")
            self.assertEqual(json.loads(args[0].data)["model"], "llama3.2:3b")
            self.assertEqual(kwargs["timeout"], 35)
            self.assertEqual(json.loads(args[0].data)["options"], {"num_predict": 256})

    def test_offline_and_control_safety(self):
        with patch("urllib.request.build_opener") as build:
            build.return_value.open.side_effect = urllib.error.URLError("offline test")
            self.assertIn(b"Install https://ollama.com", ask("why"))
        self.assertEqual(safe_reply("caf\u00e9\x1e\x1f\x1b\x03"), b"cafe")
        self.assertEqual(len(safe_reply("x" * 10000)), 2048)

    def test_cancel_drops_inflight_reply(self):
        entered, release, finished = (threading.Event() for _ in range(3))
        def oracle(text):
            entered.set(); release.wait(2); finished.set(); return b"late"
        target = io.BytesIO()
        b = Bridge(target, oracle=oracle)
        b.request("hello"); self.assertTrue(entered.wait(2))
        b.input(b"\x03"); release.set(); self.assertTrue(finished.wait(2))
        # Acquiring the generation lock makes cancellation state visible.
        with b.lock:
            self.assertEqual(b.generation, 2)
        self.assertEqual(target.getvalue(), b"\x03")


if __name__ == "__main__":
    unittest.main()
