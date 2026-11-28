"""Self-test for spike.py. Temp dirs only; no engine config is touched."""
import json, os, queue, subprocess, sys, tempfile, threading, time, unittest

SPIKE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "spike.py")
NEW = {"io.modelcontextprotocol/protocolVersion": "2026-07-28"}
LIST_CHANGED = {"jsonrpc": "2.0", "method": "notifications/tools/list_changed"}


class Spike:
    def __init__(self, d):
        self.d, self.n = d, 0
        self.p = subprocess.Popen([sys.executable, "-I", SPIKE, d], stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE, text=True)
        self.q = queue.Queue()
        threading.Thread(target=lambda: [self.q.put(l) for l in self.p.stdout], daemon=True).start()

    def send(self, **m):
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", **m}) + "\n")
        self.p.stdin.flush()

    def recv(self, timeout=2):
        return json.loads(self.q.get(timeout=timeout))

    def flip(self, to):
        path = os.path.join(self.d, "flip")
        with open(path, "w") as f:
            f.write(to)
        self.n += 1  # distinct mtime even inside one second
        t = 1_700_000_000_000_000_000 + self.n * 10**9
        os.utime(path, ns=(t, t))

    def ask(self, id, method, params=None):
        self.send(id=id, method=method, **({"params": params} if params is not None else {}))
        return self.recv()

    def wait_flip(self, to, timeout=2):
        end = time.time() + timeout
        while time.time() < end:
            try:
                if any(l["ev"] == "flip" and l["to"] == to for l in self.log()):
                    return
            except FileNotFoundError:
                pass
            time.sleep(0.05)
        raise AssertionError(f"no flip to {to} in the log")

    def log(self):
        with open(os.path.join(self.d, "log.jsonl")) as f:
            return [json.loads(l) for l in f]

    def kill(self):
        self.p.kill()
        self.p.wait()
        for f in (self.p.stdin, self.p.stdout):
            if not f.closed:
                f.close()

    def close(self):
        self.p.stdin.close()
        rc = self.p.wait(timeout=3)
        return rc


def names(r):
    return [t["name"] for t in r["result"]["tools"]]


class SpikeTest(unittest.TestCase):
    def start(self, flip=None):
        td = tempfile.TemporaryDirectory()
        self.addCleanup(td.cleanup)
        if flip:
            with open(os.path.join(td.name, "flip"), "w") as f:
                f.write(flip)
        s = Spike(td.name)
        self.addCleanup(s.kill)
        return s

    def test_legacy_client_sees_add_then_remove(self):
        s = self.start()
        r = s.ask(1, "initialize", {"protocolVersion": "2025-06-18", "clientInfo": {"name": "t", "version": "1"}})
        self.assertEqual(r["result"]["protocolVersion"], "2025-06-18")
        self.assertIs(r["result"]["capabilities"]["tools"]["listChanged"], True)
        self.assertEqual(names(s.ask(2, "tools/list")), ["spike_alpha"])
        s.flip("B")
        self.assertEqual(s.recv(), LIST_CHANGED)
        self.assertEqual(names(s.ask(3, "tools/list")), ["spike_alpha", "spike_beta"])
        s.flip("A")
        self.assertEqual(s.recv(), LIST_CHANGED)
        self.assertEqual(names(s.ask(4, "tools/list")), ["spike_alpha"])
        r = s.ask(5, "tools/call", {"name": "spike_beta"})
        self.assertIs(r["result"]["isError"], True)
        self.assertEqual(r["result"]["content"][0]["text"], "spike_beta is not offered now")
        s.close()
        log = s.log()
        self.assertEqual([l["to"] for l in log if l["ev"] == "flip"], ["B", "A"])
        call = [l for l in log if l.get("method") == "tools/call"][0]
        self.assertEqual(call["tool"], "spike_beta")
        self.assertIs(call["offered"], False)
        init = [l for l in log if l.get("method") == "initialize"][0]
        self.assertEqual((init["protocol"], init["client"]), ("2025-06-18", "t 1"))

    def test_listen_stream_gets_acknowledged_then_notified(self):
        s = self.start()
        sub = "io.modelcontextprotocol/subscriptionId"
        s.send(id=7, method="subscriptions/listen",
               params={"_meta": NEW, "notifications": {"toolsListChanged": True}})
        ack = s.recv()
        self.assertEqual(ack["method"], "notifications/subscriptions/acknowledged")
        self.assertEqual(ack["params"]["_meta"][sub], 7)
        self.assertEqual(ack["params"]["notifications"], {"toolsListChanged": True})
        s.flip("B")
        n = s.recv()
        self.assertEqual(n["method"], "notifications/tools/list_changed")
        self.assertEqual(n["params"]["_meta"][sub], 7)
        s.wait_flip("B")
        with self.assertRaises(queue.Empty):
            s.recv(timeout=0.8)  # exactly one
        r = s.ask(8, "tools/list", {"_meta": NEW})
        self.assertEqual(r["result"]["resultType"], "complete")

    def test_cancelled_listen_stream_gets_nothing(self):
        s = self.start()
        s.send(id=7, method="subscriptions/listen",
               params={"_meta": NEW, "notifications": {"toolsListChanged": True}})
        self.assertEqual(s.recv()["method"], "notifications/subscriptions/acknowledged")
        s.send(method="notifications/cancelled", params={"requestId": 7})
        s.flip("B")
        s.wait_flip("B")
        with self.assertRaises(queue.Empty):
            s.recv(timeout=1.0)

    def test_initialized_client_with_a_stream_gets_only_the_meta_notification(self):
        s = self.start()
        s.ask(1, "initialize", {"protocolVersion": "2025-06-18", "clientInfo": {"name": "t", "version": "1"}})
        s.send(id=7, method="subscriptions/listen",
               params={"_meta": NEW, "notifications": {"toolsListChanged": True}})
        s.recv()  # acknowledged
        s.flip("B")
        n = s.recv()
        self.assertEqual(n["params"]["_meta"]["io.modelcontextprotocol/subscriptionId"], 7)
        s.wait_flip("B")
        with self.assertRaises(queue.Empty):
            s.recv(timeout=0.8)  # no extra bare notification

    def test_new_revision_client_without_listen_gets_no_notification(self):
        s = self.start()
        r = s.ask(1, "tools/list", {"_meta": NEW})
        self.assertEqual(names(r), ["spike_alpha"])
        s.flip("B")
        s.wait_flip("B")
        with self.assertRaises(queue.Empty):
            s.recv(timeout=1.5)

    def test_a_process_started_after_a_flip_serves_the_flipped_set(self):
        s = self.start(flip="B")
        self.assertEqual(names(s.ask(1, "tools/list")), ["spike_alpha", "spike_beta"])
        s.close()
        first = s.log()[0]
        self.assertEqual((first["ev"], first["set"]), ("start", "B"))

    def test_ping_is_answered(self):
        s = self.start()
        self.assertEqual(s.ask(3, "ping")["result"], {})

    def test_log_holds_no_payload(self):
        s = self.start()
        r = s.ask(1, "tools/call", {"name": "spike_alpha", "arguments": {"note": "hunter2-sentinel"}})
        self.assertEqual(r["result"]["content"][0]["text"], "alpha ok")
        s.close()
        with open(os.path.join(s.d, "log.jsonl")) as f:
            raw = f.read()
        self.assertNotIn("hunter2-sentinel", raw)
        log = s.log()
        self.assertEqual((log[0]["ev"], log[0]["set"]), ("start", "A"))
        self.assertTrue(all(isinstance(l["pid"], int) for l in log))

    def test_unknown_method_is_logged_and_refused(self):
        s = self.start()
        self.assertEqual(s.ask(9, "foo/bar")["error"]["code"], -32601)
        self.assertEqual(s.close(), 0)
        log = s.log()
        self.assertTrue(any(l["ev"] == "recv" and l["method"] == "foo/bar" for l in log))
        self.assertEqual(log[-1]["ev"], "eof")


if __name__ == "__main__":
    unittest.main()
