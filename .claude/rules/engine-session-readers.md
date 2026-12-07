# Reading an engine's own session store

`src-tauri/src/usage/` reads files and databases other apps own. Each of these
cost a fix round on 2026-12-07 (`docs/plans/2026-12-07-usage-unused-loosen-opencode.md`).

- **A read-only open of a WAL database still writes.** SQLite rewrites `-shm`
  on every read, so a watcher on that folder wakes on Hanger's own read and
  sweeps forever. Drop `-shm`-only events (`worker.rs` → `wakes`) and watch
  the folder non-recursively (`watch_mode`).
- **One malformed row fails the whole query.** `json_extract` over a column
  another app writes raises "malformed JSON" for every row; guard it with
  `CASE WHEN json_valid(..) THEN json_extract(..) END`, not `AND`, whose term
  order SQLite does not fix (`opencode.rs` → `CALL_PARTS`, `829b34c8`).
- **ruzstd's `StreamingDecoder` reads one frame.** Codex's `.jsonl.zst` files
  hold several; `tail.rs` → `Frames` loops `FrameDecoder` until EOF.
