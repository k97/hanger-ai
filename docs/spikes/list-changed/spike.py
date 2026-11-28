"""A stdio MCP server whose tool list flips when <spike_dir>/flip changes.

Usage: python3 spike.py <spike_dir>. Stdlib only, single-threaded, newline-delimited JSON-RPC.
Sets: A = [spike_alpha], B = [spike_alpha, spike_beta]. The target set is the content of
<spike_dir>/flip (read at start, re-read when its st_mtime_ns changes, polled every 500 ms);
no file means A.

Notification routing (spec 2026-07-28: /specification/2026-07-28/server/tools "List Changed
Notification" and /basic/patterns/subscriptions):
- subscriptions/listen with notifications.toolsListChanged: first
  notifications/subscriptions/acknowledged, then notifications/tools/list_changed, both with
  params._meta["io.modelcontextprotocol/subscriptionId"] = the listen request's id.
  notifications/cancelled naming that id ends the stream.
- initialize and no open stream: unprompted notifications/tools/list_changed, no _meta.
- anyone else: nothing.

Replies: ping -> {}; initialize echoes the client's protocolVersion and declares
tools.listChanged; a request whose params._meta carries the protocolVersion key gets
resultType "complete"; a call to a tool outside the current set is a result with isError;
an unknown method with an id is error -32601.

<spike_dir>/log.jsonl: one object per line, appended and flushed, never any params or
arguments. Every line has t (UTC, ms), pid, ev:
  start  set                      (written before stdin is read)
  recv   method, id (null for a notification); protocol (initialize params or _meta);
         client "<name> <version>"; tools_list_changed (subscriptions/listen);
         tool, offered (tools/call)
  reply  id; tools (names, on tools/list)
  send   method, sub (subscription id or null)
  flip   to ("A" or "B")
  eof
"""
import datetime, json, os, select, sys

VER_KEY = "io.modelcontextprotocol/protocolVersion"
SUB_KEY = "io.modelcontextprotocol/subscriptionId"
SCHEMA = {"type": "object", "additionalProperties": False}
TOOLS = {"spike_alpha": "alpha ok", "spike_beta": "beta ok"}
SETS = {"A": ["spike_alpha"], "B": ["spike_alpha", "spike_beta"]}

d = sys.argv[1]
flip_path = os.path.join(d, "flip")
log_f = open(os.path.join(d, "log.jsonl"), "a")
current, streams, legacy = "A", {}, False  # streams: listen id -> True


def log(ev, **kw):
    t = datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="milliseconds")
    log_f.write(json.dumps({"t": t, "pid": os.getpid(), "ev": ev, **kw}) + "\n")
    log_f.flush()


def out(msg, sub=None):
    sys.stdout.write(json.dumps({"jsonrpc": "2.0", **msg}) + "\n")
    sys.stdout.flush()
    if "method" in msg:
        log("send", method=msg["method"], sub=sub)


def flip_state():
    try:
        st = os.stat(flip_path)
        with open(flip_path) as f:
            return st.st_mtime_ns, f.read().strip()
    except OSError:
        return None, None


def notify(method, **params):
    for sub in streams:
        out({"method": method, "params": {**params, "_meta": {SUB_KEY: sub}}}, sub)
    if legacy and not streams:
        out({"method": method}, None)


def handle(m):
    global legacy
    method, id_, p = m.get("method"), m.get("id"), m.get("params") or {}
    meta = p.get("_meta") or {}
    info = {}
    proto = p.get("protocolVersion") if method == "initialize" else meta.get(VER_KEY)
    if proto:
        info["protocol"] = proto
    ci = p.get("clientInfo")
    if method == "initialize" and ci:
        info["client"] = f"{ci.get('name')} {ci.get('version')}"
    if method == "subscriptions/listen":
        info["tools_list_changed"] = bool((p.get("notifications") or {}).get("toolsListChanged"))
    if method == "tools/call":
        info["tool"] = p.get("name")
        info["offered"] = p.get("name") in SETS[current]
    log("recv", method=method, id=id_, **info)

    if method == "notifications/cancelled":
        streams.pop(p.get("requestId"), None)
    if id_ is None:
        if method == "notifications/initialized":
            legacy = True
        return
    if method == "subscriptions/listen":
        if info["tools_list_changed"]:
            streams[id_] = True
            out({"method": "notifications/subscriptions/acknowledged", "params": {
                "_meta": {SUB_KEY: id_}, "notifications": {"toolsListChanged": True}}}, id_)
        return  # the listen request stays open; it has no reply
    extra = {"resultType": "complete"} if VER_KEY in meta else {}
    reply = {}
    if method == "ping":
        res = {}
    elif method == "initialize":
        legacy = True
        res = {"protocolVersion": proto, "serverInfo": {"name": "spike", "version": "0"},
               "capabilities": {"tools": {"listChanged": True}}}
    elif method == "tools/list":
        res = {"tools": [{"name": n, "description": n, "inputSchema": SCHEMA} for n in SETS[current]]}
        reply = {"tools": SETS[current]}
    elif method == "tools/call":
        ok = info["offered"]
        text = TOOLS[p["name"]] if ok else f"{p.get('name')} is not offered now"
        res = {"content": [{"type": "text", "text": text}], "isError": not ok}
    else:
        out({"id": id_, "error": {"code": -32601, "message": "method not found"}})
        log("reply", id=id_)
        return
    out({"id": id_, "result": {**res, **extra}})
    log("reply", id=id_, **reply)


mtime, content = flip_state()
if content in SETS:
    current = content
log("start", set=current)
buf, fd = b"", sys.stdin.fileno()
while True:
    if select.select([fd], [], [], 0.5)[0]:
        data = os.read(fd, 65536)
        if not data:
            log("eof")
            break
        buf += data
        while b"\n" in buf:
            line, buf = buf.split(b"\n", 1)
            if line.strip():
                handle(json.loads(line))
    new_mtime, content = flip_state()
    if new_mtime != mtime:
        mtime = new_mtime
        if content in SETS:
            current = content
            log("flip", to=current)
            notify("notifications/tools/list_changed")
