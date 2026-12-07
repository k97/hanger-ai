# Invariants

Things a change could plausibly break without any test obviously failing.
Moved from `CLAUDE.md` unchanged; citations are to the code that makes each
one true.

**Bundle identifier is `com.rkarthik.hanger`** (`src-tauri/tauri.conf.json:5`).
It keys the app's data directory and its update identity; changing it strands
every existing install's database and preferences.

**The crate is `tauri-app`, the lib is `tauri_app_lib`**
(`src-tauri/Cargo.toml:2`, `:9`). The names look like scaffolding left over
from `create-tauri-app`, but `main.rs` and every integration test import
`tauri_app_lib`. Renaming is a mechanical change with a wide blast radius.

**Counts come from the backend, never from the frontend.** One function,
`count_assets(db_path, root)` (`src-tauri/src/scanner.rs:9`), is the source
for every count on screen, exposed as the `get_asset_counts` command. The
frontend renders what it is given. `.length` on a filtered array, a `reduce`
over inventory, or a sum of category arrays is a counting implementation and
is forbidden — enforced by `src/__tests__/no-frontend-counting.test.ts`, which
fails on any match not on an explicit allowlist, and also fails when an
allowlist entry stops matching. A boolean derived from an array
(`names.length > 0`) is not a count and passes; a `const fooCount = x.length`
is and does not. The guard fails every `.reduce(`, whatever it computes: a
common-prefix fold went red on 2026-12-07 and was rewritten as a loop
(`listRowCopy.ts` → `belowShared`) rather than allowlisted.

**Link state is derived at read time, not stored.** The `links` table has a
`mechanism` column (`src-tauri/src/preferences.rs:256`) but no `state` column;
`update_link_state` persists only `dest_hash` and `last_verified_at`
(`preferences.rs:1171-1178`). Whether a link is linked, drifted, or dangling
is recomputed from the filesystem on each read. Do not add a cached state
column without deciding what invalidates it.

**Schema changes are `PRAGMA user_version` migrations in
`preferences.rs::init_db`.** There are no `.sql` files and no migration
directory. The store is at version 8. That number has gone stale here four times, so
treat `src-tauri/tests/store_migration_tests.rs` as the source of truth and
this line as a hint — the tests pin every version and fail when one moves;
this prose does not.

**Styling is semantic tokens only.** No raw hex, no `text-red-500`. Enforced
by `src/__tests__/no-off-token-styles.test.ts` against a file-and-line
allowlist. See `.claude/DESIGN.md` for the token set. The guard reads every
line of every non-test `.tsx` file — prose and comments included — for bare
`rounded`/the Tailwind radius scale, `shadow` (only `shadow-overlay` passes),
the retired tokens `hairline`/`ink-mute`/`surface-elevated`, and `text-[Npx]`.
In comments write "radius", "elevation", "the --line border".

**Type takes a role, an icon takes a box.** Text roles live in
`src/components/typeRoles.ts` (13 body, 12 secondary, 11 badges; leadings
`leading-body/caption/code/display`; sentence-case heads, no `uppercase`);
new UI imports them, never re-declares the strings.
`src/__tests__/type-roles.test.ts` scans every non-test `.tsx` under `src/`,
and its `ALLOW` list is the migration to-do, not an exemption pool. Icons:
`strokeFor(box)` in `icons.tsx` is the one stroke rule (`max(1.5, 24/box)`);
shell marks are 16, rows 14, chevrons 12–13. `icon_weight.test.ts` pins the
values and the sites changed on 2026-08-28 only — a new `size={15}` or a
literal `strokeWidth` in a component passes it. `.claude/DESIGN.md` §2, §4.

**No blocking webview dialogs.** `window.confirm/alert/prompt` and bare
`confirm(` are banned across `src/`, enforced by
`src/__tests__/no-blocking-dialogs.test.ts`. Native
`@tauri-apps/plugin-dialog` surfaces are allowed but must be imported under an
alias so call sites stay distinguishable.

**Asset reaping is off by default** behind `HANGER_ENABLE_REAP`
(`README.md` → Design decisions). It is disabled because it caused data loss twice when
transient unmounts or interrupted walks made live assets look stale.

**The two redactors keep separate loops but share their predicates.**
`mcp::redact::redact_launch` gets the argv vector and can be exact;
`mcp::observe::redact` gets one flat command line from the process table and
cannot. Both outputs reach the screen — the panel and the undeclared-servers
disclosure. `SECRET_WORDS`, `looks_secret` and `HEADER_FLAGS` live once, in
`mcp::redact`, and `observe` imports them. A second copy is how a bearer token
shipped: `observe` was fixed for two leak shapes and never learned the header
handling its sibling already had, under a comment asserting parity that no test
exercised. Adding a rule to one side without the other is the failure mode.

**Window dragging does not use Tauri's `data-tauri-drag-region`.** It failed
twice in ways no test could see. A bare attribute fires only on the pointer's
exact target (drag.js: `return el === composedPath[0]`), so any positioned
element covering the cap's drag overlay killed dragging for the whole strip —
Phase 2b broke every inspector drag that way. And on macOS drag.js asks Rust to
drag after the press has been dispatched, so tao finds no mouse-down for the
Window Server: on 2026-11-28, 30 real presses all reached the page and asked
for a drag, and the window moved on 8 (tao#1371). The cap rows now take
`onCapMouseDown`/`onCapMouseUp` (`windowDrag.ts`) and call `start_window_drag`
(`window_drag.rs`), which drags with the press a native event monitor cached as
it arrived. `cap_window_drag.test.tsx` fails if any element opts back in to
Tauri's drag. The trap that remains: React events bubble through the DOM a cap
renders, so a non-control popup inside a cap moves the window unless it opts
out with `data-tauri-drag-region="false"`, as `FindingPopover` does.

**The global focus ring is unlayered, and so must any opt-out be.**
`index.css` draws the one focus ring with a bare `:focus-visible` rule
outside every `@layer`; Tailwind utilities live in `@layer utilities`, and
an unlayered declaration outranks a layered one regardless of specificity.
So `focus:outline-none` / `focus-visible:outline-none` on an element do
nothing here — six pre-existing sites carry them inertly, and the search
palette shipped a black box around its field until the review read the
built CSS. The palette's exception is an unlayered rule beside the global
one (`[cmdk-input]:focus-visible { outline: none; }`), documented in
`DESIGN.md` §3. Do not move the global rule into a layer: that would
silently disarm those six sites at once.

**One provider key goes in over IPC as a secret, and none comes out.** `set_ai_key` takes a
provider key the person typed into a write-only field; that is the only inbound
secret Hanger accepts, and nothing returns one: `get_ai_key_status` sends a
`KeySource` (`agent::key`), never a value, and `SecretKey`
(`agent::keystore`) has no `Debug`, `Display`, `Clone` or `Serialize`, with a
`compile_fail` doctest keeping it so. Every `Err` from the three commands is a
fixed code; no Keychain message crosses. `src-tauri/tests/ai_key_leak_tests.rs`
is the guard: it scans the definition of every `Serialize` type for a
key-bearing field name (strict under `src/agent/`, a weaker word set across
`src/`, `json!` literals included) and sends a sentinel key through
`agent::key::save_key` into a `MemoryStore`, asserting it appears in no reply,
error string or log line. The scan reads field names as text, so it cannot see
a name built at run time, a type serialised through `cfg_attr(.., derive(Serialize))`
or a hand-written `Serialize` impl, or a key held under an innocent field name.
Those are known limits, not covered cases. `KeychainStore` is built only in `agent/keystore.rs` and
`lib.rs`, so no test touches the real Keychain (`agent_keystore_tests.rs`).
The Add server screen also sends the person's pasted server entry over IPC,
as a parsed `NewServer` (the launch command and arguments or URL, names and
variable names; a literal env or header value, and the value of an `-e` or
`--env` pair anywhere in a docker, podman, nerdctl or finch launch, never leave
the webview). That is configuration, not a
stored secret, and it crosses once per check and once per engine written. The
judge (`check_new_server`, `entry::check`, `launch_is_secret`) refuses
token-shaped arguments, a `NAME=value` after an `-e` or `--env` anywhere in a
docker, podman, nerdctl or finch launch (every word is read, no image is
looked for, so a flag after the image is read too: a rare false refusal that
is accepted), a URL's user name or password, any query, fragment or `@` that
`sanitise_url` cuts, and token-shaped names (a server's name included),
answering with a code (and the field, where `entry::check` refused it) and
never the text, and its reply carries none of what it was sent;
`src-tauri/tests/mcp_add_gate_tests.rs` plants a canary in each position and
asserts that. A secret that is not credential-shaped and sits in some other
argument is not found. `ai_key_leak_tests.rs` does not cover this path.

**Write transactions on `asset_search` open `BEGIN IMMEDIATE`, and the
index writers set their own busy timeout.** The store runs a rollback
journal; rusqlite's default busy timeout is 5 s. Opening a server panel no
longer rescans (`6ddc58c`, 2026-11-25), so nothing is known to hold the write
lock that long now. A Rescan takes it once per statement, briefly: every
statement on the scan's one connection commits on its own. The store's other
writers take it too (preferences, links, deploy checksums, the probe cache,
and the two index writers themselves). Two facts make the default shape
fail *without waiting*, however briefly the other writer holds the lock:
`index_probe_tools` reads before it writes, and even a first-statement
`DELETE` on the FTS5 table performs a read first, because FTS5's vtable
constructor reads its shadow config table when the statement is prepared — so a `Deferred` transaction already
holds SHARED when it needs RESERVED and SQLite returns `SQLITE_BUSY`
instead of invoking the busy handler. `search.rs` opens both writers
`Immediate` with a 30 s timeout and logs the SQLite error text (log only).
Two live defects, 2026-08-28; the contention tests in `search_tests.rs`
pin both.
