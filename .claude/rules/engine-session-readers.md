# Reading an engine's own session store

`src-tauri/src/usage/` reads files and databases other apps own. Each of these
came up building usage counting on 2026-12-07 (`docs/plans/2026-12-07-usage-unused-loosen-opencode.md`).

- **A read-only open of a WAL database still writes.** SQLite rewrites `-shm`
  on every read, so a watcher on that folder wakes on Hanger's own read and
  sweeps forever. Drop `-shm`-only events (`worker.rs` → `wakes`). Watch a
  database's folder non-recursively too (`watch_mode`), or the app's own
  `log/` and `snapshot/` churn wakes a sweep.
- **One malformed row fails the whole query.** `json_extract` over a column
  another app writes aborts the statement on the first bad row; guard it with
  `CASE WHEN json_valid(..) THEN json_extract(..) END`, not `AND`, whose term
  order SQLite does not fix (`opencode.rs` → `CALL_PARTS`, `829b34c8`).
- **ruzstd's `StreamingDecoder` reads one frame.** The archives here were one
  frame each, but a `.zst` may hold several (Codex may append one; `cat a.zst
  b.zst` is valid), so `tail.rs` → `Frames` loops `FrameDecoder` until EOF.
