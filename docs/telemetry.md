# Hanger Telemetry & Privacy Documentation

Hanger is designed as a local-first application, putting developer data privacy first. Crash reporting is opt-in and defaults to off. Usage analytics default to **on**,
shown pre-enabled on the onboarding consent step so the choice is visible and can
be refused before any event is sent; an explicit refusal is stored and wins over
the default. Both are sanitised locally to prevent path or credential disclosure.

---

## 1. Sentry Crash Reporting

### DSN Resolution & Lifecycle
- **Compile-Time Binding:** Sentry DSN is resolved at compile time using `option_env!("SENTRY_DSN")`. If this env variable is missing during build, crash reporting is permanently disabled (absent-safe).
- **Consent Check:** Sentry is only initialized at startup if the database preference `consent_crash` is `"true"`.
- **Dynamic Revocation:** If `consent_crash` is toggled off mid-session:
  1. The global consent atom `CRASH_CONSENT_ENABLED` is set to `false`.
  2. Sentry's client is detached dynamically by calling `sentry::Hub::current().bind_client(None)`.
  3. No subsequent error traces or logs are caught or dispatched.

### Local Sanitisation (`before_send`)
Every caught exception, panic, or log is routed through `before_send_sanitised` before reaching Sentry. The sanitiser scrubs:
- **Messages & Exceptions:** Replaces absolute system paths (e.g., `/Users/username/`) with `~` or `<sanitised>`, and filters scan warning signatures like `"Permission denied: <path>"`.
- **Breadcrumbs, Extras, and Tags:** Traverses all metadata key-value collections and replaces strings matching path indicators, GitHub tokens (`gho_`), or other secrets with redacted placeholders.
- **Fail-Safe Gate:** If `CRASH_CONSENT_ENABLED` is `false` when `before_send` triggers, the event is immediately discarded (`None` returned).

---

## 2. Google Analytics 4 (GA4) Measurement Protocol

### Endpoint & Secrets
- **Measurement ID:** compiled in as `DEFAULT_MEASUREMENT_ID`. A measurement ID is a
  public identifier rather than a credential, the same call this project makes for the
  Sentry DSN. `GA4_MEASUREMENT_ID` overrides it at build time.
- **API secret:** `GA4_API_SECRET`, injected at build time using `option_env!`, with no
  default. Absent secret means nothing is sent, which is what keeps a developer build
  out of the production property. It must belong to the same data stream as the
  measurement ID; a mismatched pair is rejected with 401.
- **Delivery is checked:** a non-2xx response is logged with its status, and the
  request URL — which carries the API secret — is never part of any log line.
- **Endpoint:** Dispatches HTTPS POST payloads to the Measurement Protocol endpoint:
  - Production: `https://www.google-analytics.com/mp/collect`
  - Debug Validation: `https://www.google-analytics.com/debug/mp/collect` (used in test profiles or when `GA4_DEBUG_ENDPOINT` is set).

### Client ID Management
- **Generation:** On granting consent, a random UUID v4 is minted and saved as `telemetry_client_id` in the local SQLite preferences store.
- **Scrubbing:** The client ID is entirely local and decoupled from system identifiers. Upon revoking consent, the `telemetry_client_id` key is permanently deleted from the store.

### Session Parameters (every event)

GA4 shows a person in Realtime and the engagement reports only when the event carries
`session_id` and `engagement_time_msec` (Measurement Protocol reference: "Common event
parameters like session_id and engagement_time_msec are important for user activity to
display in reports like Realtime"). `telemetry::build_payload` adds both to every event
after the consent, secret and client-id gates in `track_event_async`:

- **`session_id`** — unix seconds at the session's first event, sent as a string. A new
  session starts after thirty minutes without an event, GA4's own boundary
  (`telemetry::SESSION_TIMEOUT_MS`); exactly thirty minutes is still the same session.
- **`engagement_time_msec`** — milliseconds since the previous event in the session, `1`
  for the first (a zero would not count the user as active). This is the gap between
  events, not measured focus time; an idle app inflates it up to the session boundary.

The session is a pure state machine fed a clock (`telemetry::Session::touch`), pinned in
`src-tauri/tests/telemetry_session_tests.rs`. `first_visit` and `session_start` cannot be
sent over the Measurement Protocol, so "New users" never populates; sessions are derived
from `session_id` alone.

### Tracked Event Call-Sites & Payload Schema

All payloads carry counts, categories, durations and fixed screen names only — **NEVER
paths, names, or file content.**

#### A. `scan_completed`
- **Call-Site:** Background thread scan walk task completion in `src-tauri/src/lib.rs`.
- **Parameters:**
  ```json
  {
    "skills_count": 5,
    "agents_count": 2,
    "tools_count": 12,
    "rules_count": 4
  }
  ```

#### B. `asset_deployed`
- **Call-Site:** End of `execute_deploy` in `src-tauri/src/lib.rs`.
- **Parameters:**
  ```json
  {
    "category": "skills" | "rules" | "agents" | "tools" | "unknown",
    "mode": "symlink" | "copy"
  }
  ```

#### C. `rules_merge_completed`
- **Call-Site:** Completion of transactional write in `execute_deploy_merged_rule` in `src-tauri/src/lib.rs`.
- **Parameters:**
  ```json
  {
    "merged_size": 2548
  }
  ```

#### D. `settings_export`
- **Call-Site:** Success return of `export_preferences` command in `src-tauri/src/lib.rs`.
- **Parameters:** `{}`

#### E. `settings_import`
- **Call-Site:** Successful SQLite commit in `import_preferences` command in `src-tauri/src/lib.rs`.
- **Parameters:** `{}`

#### F. `onboarding_completed`
- **Call-Site:** Intercepted in `set_preference` when `onboarding_complete` changes to `"true"`.
- **Parameters:** `{}`

#### G. `consent_changed`
- **Call-Site:** Intercepted in `set_preference` when `consent_crash` or `consent_usage` values change.
- **Parameters:**
  ```json
  {
    "crash_consent": true | false,
    "usage_consent": true | false,
    "state": "on" | "off" | "crash_on" | "crash_off"
  }
  ```

#### H. `engine_icon_unmapped`
- **Call-Site:** `report_unmapped_engine` command in `src-tauri/src/lib.rs`, invoked once
  per session by the webview when `BrandIcon` draws the generic mark for an engine it
  has no mark for (`src/utils/reportUnmappedEngine.ts`).
- **Parameters:** `engine_key` (a backend-minted product identifier, sanitised by
  `sanitise_engine_key`: lowercase, ≤48 chars, `[a-z0-9_.-]` only) and, when one was
  given, `engine_name` (≤64 chars, no path separators). Anything outside that shape is
  dropped before dispatch.

#### I. `page_view`
- **Call-Site:** `track_screen_view` command in `src-tauri/src/lib.rs`, invoked by the
  effect on `selectedSidebarItem` in `src/App.tsx` — once for the screen restored at
  startup (after onboarding, once the stored selection has been read) and once per
  change. Every route — rail, palette, flyout, "show engine assets" — converges there.
- **Parameters:** `page_title` and `page_location` (`hanger://<title>`), where the title
  is one of ten fixed names: `my_machine`, `needs_review`, `link_map`,
  `recent`, `presets`, `plugins`, `settings`, `engines`, `design_system`, `repo`. The webview maps its sidebar ids onto these
  (`src/utils/screenName.ts`); a repository screen reports as `repo`, never its path, and
  `telemetry::screen_page` drops any other string, so a path cannot become a title even
  if the map falls behind.
- **Why `page_view` and not `screen_view`:** the property is a `G-` web stream, and
  `screen_view` "is available only for App streams". `page_view` populates the
  Pages and screens report and `screenPageViews` with nothing to register.

---

## 2b. PostHog (webview)

Added 2026-11-27 alongside GA4 and Sentry, not in place of them; whether it
replaces either is an open TODO.

- **Build-time binding:** `src/posthog.ts` reads `VITE_POSTHOG_KEY` and
  `VITE_POSTHOG_HOST`, which `release.yml` passes from repository secrets of
  the same names. Without both, PostHog is never initialised and every call
  site is a no-op.
- **Consent:** the SDK starts opted out. `setPostHogConsent(usage, crash)` is
  called once onboarding is complete and whenever either Settings toggle
  changes. `before_send` passes `$exception` only with crash consent and every
  other event only with usage consent.
- **Off by configuration** (pinned by `src/posthog.test.ts`): autocapture,
  rage clicks, dead clicks, heatmaps, page views and page leaves, performance
  capture, session recording, surveys, web experiments, feature flags, and
  loading any remote script. Clicked text in Hanger is asset names, server
  names and file paths, so nothing is read from the DOM.
- **Events:** `mcp_server_switch_changed` (`enabled`, `scope`), `skill_switch_changed` (`enabled`),
  `mcp_server_added` (below), `asset_link_completed` (`asset_category`, `mechanism`,
  `all_landed`), `repositories_linked`. No path,
  asset name, server name or URL is sent.
- **`mcp_server_added`:** sent by `announceEntries` (`src/hooks/useMcpSwitch.ts`) through `captureAdded`
  (`src/addTelemetry.ts`), once per add or copy that wrote at least one engine. An add that wrote none, and an Undo,
  send nothing. What rides is fixed words and whole numbers, each from a closed set: `engines_ticked`,
  `engines_added` and `engines_refused` (whole numbers from 0 to 99: the engines the add reached, and how many were
  written and refused; a figure outside that range stops the event instead of being sent as another number), `scope`
  (`global` or `repository`), `source` (one of `form`, `copy`, `command`, `url`, `json`, `cli`, `link`, `registry`)
  and, only when an engine was refused, `first_refusal`. A `scope` or `source` outside its list goes as `unknown`.
  `first_refusal` is one of the add table's codes (the keys of `ADD_LINES` in `src/utils/switchCopy.ts`, the codes an
  add or its Undo can refuse with) or the fixed word `other`; a code the table does not list is never sent, whatever
  its shape, so a server's name cannot ride in it. The Add server screen is the only caller. It hands the group of engines it ticked, written and refused, so
  `engines_ticked` is their number, and `source` is `command`, `url`, `json`, `cli` or `link` for what was pasted,
  `registry` for a Registry listing it filled in, or `copy` from Copy to…. `form`, the old form's source, has no
  sender since A3 and stays in the closed list. The event goes when the pane closes (every engine written, or Done
  with some still added), so an add abandoned on its result rows sends nothing. `captureAdded` builds the properties from those named
  fields and copies nothing else, so a server name, command, URL, repository or engine path has nowhere to ride.
  `src/addTelemetry.test.ts` pins the key list with and without `first_refusal`, fails on an extra key, and passes
  names in as `scope`, `source` and `first_refusal` to show none comes out. Not claimed: those tests mock `capture`,
  so they show what Hanger hands to PostHog and not what arrives.
- **AI events:** the Ask bar, the Agent's runs and the AI keys section send twelve more,
  all through `captureAsk` in `src/askTelemetry.ts`. The helper lists the keys each event may
  carry and checks each value against a fixed shape, so anything else is dropped before
  `posthog.capture` is called. `src/askTelemetry.test.ts` pins the key list per event. Each
  event fires from one place, where the act happens, and the run's outcome is read from the
  Agent's own finish event in `useAgentRun`, not from Rust.
  - `ask_opened`: `surface` (`pill`, `shortcut` or `palette`) and `screen`, one of the ten
    page_view names. Fires when the card opens, once.
  - `ask_sent`: `provider`, `source` (`typed`, `suggestion` or `retry`), `earlier_turns` (how
    many turns the thread already held) and `full_screen`. A typed question that matches a
    suggestion word for word reads as `suggestion`.
  - `ask_finished`: `provider`, `model`, `outcome` (`answered`, `tokens_reached`,
    `turns_reached`, `cancelled`, `timed_out` or `failed`), `failure` (the backend's fixed
    code, for a failed run), `http_status` (when the provider replied), `turns`, `tokens` and
    `shortened`. A run the backend refuses to start has no finish event, so it is reported
    here as `failed` with the start code (`no_key`, `busy` and the like) and no figures.
    `model` is the one stored for the provider, which the run replaces with the default if
    the stored one is no longer listed.
  - `ask_stopped`, `ask_new_chat` (only when the thread held something) and
    `ask_history_opened` (a past thread was loaded, not the menu opened): no properties.
  - `ask_expanded`: `full_screen`, the state it moved to.
  - `ask_answer_copied`: no properties. Fires when the clipboard accepted the answer's text from the Copy
    answer button under the newest answer; neither the text nor its length is sent.
  - `ai_key_saved`, `ai_key_removed` and `ai_provider_picked`: `provider`. `ai_model_picked`:
    `provider` and `model`. Each fires after the backend accepts the change.
  - Never sent: the question or its length, the answer, a tool line, a thread title or id,
    a run id, an asset, server, engine or repository name or path, any text from the provider
    (its error message or status string), a key, a fragment of one, its length, or where it
    came from. `model` is the only free string besides the failure code, and it must look
    like a public model id: a fine-tune's `ft:org:name` fails the check and is left out.
    Every other property is a fixed word, a boolean or a whole number.
  - Not claimed: the test uses a mocked `capture`, so it shows what Hanger hands to PostHog,
    not what arrives, and it cannot show the consent gate working in the running app.
  - GA4 and Sentry are untouched. None of these events goes through either, and the
    Measurement Protocol events above stay as they were.
- **Logs:** `hanger renderer initialized` (`onboarding_state`),
  `hanger scan completed` (no attributes), `hanger scan failed`. Written only
  with usage consent, checked in `posthogAppLogger` itself, because logs go
  through PostHog's logs extension rather than `before_send`. That extension
  loads as a remote script, which is turned off, so logs may never send at
  all: unverified.
- **Exceptions:** unhandled errors and rejections, and React root errors via
  `captureException` before the existing Sentry handler. Console errors are not
  captured.
- **Identity:** the SDK's own anonymous id, persisted in the webview. Revoking
  usage consent opts out of capture; unlike GA4's `telemetry_client_id`, the
  id is not deleted.

## Other outbound requests

Hanger asks `registry.npmjs.org` for each installed engine CLI's newest published version: one GET to the package's dist-tags, once a day per CLI that has an npm package (Antigravity has none), and again whenever the user presses Refresh with update checks on. It sends reqwest's default headers and nothing about the machine, though the registry sees the IP address as any web request shows it. It is not telemetry and does not follow the usage-consent setting; the `engine_update_checks` preference set to `"off"` stops it. `docs/ipc.md` → `get_engine_status` has the details.

The Agent can search GitHub for skills (`search_skills`, `src-tauri/src/agent/host_tools.rs`). One search runs `gh skill search` once with the person's words, at most 4 times in a run, and asks `gh` for 8 results. A call runs `gh skill --help`, `gh auth status` and then the search, each cut off after 30 seconds, so one call can take up to 90 seconds in the worst case and four up to six minutes, inside the run's ten-minute limit; a cancel ends it at once. `gh`'s output is read whole, with no size cap beyond `--limit 8`. It is not telemetry and does not follow the usage-consent setting. `gh` holds the person's own GitHub token and uses it, so **GitHub receives each query as that GitHub account**; Hanger never reads or sends the token, and a `gh` that is not installed or not signed in means no search runs. What goes out is the query and nothing else of Hanger's: no machine path, no skill list, no key. GitHub sees the IP address, as any web request shows it. Every word of a query must be a word in the person's own questions in the thread (not an earlier answer, and not the subject line or a name the model read in a tool reply), so a name from the person's machine does not leave unless they typed it, and their own words can still carry something private. The Ask bar's step line shows the query as it was sent, as the request begins, so the person reads it as it leaves and not before. There is no setting that stops it: a person who does not want searches does not have `gh` signed in. No PostHog or GA4 event carries the query (`useAgentRun.detail.test.ts` pins that for PostHog).

The Agent can also ask to install a skill it found (`propose_install_skill`, `src-tauri/src/agent/host_tools.rs`, with `skill_source::pin` and `skill_source::fetch`). Hanger's own HTTP client, in the app's process and never in the MCP child, then makes four kinds of request, only after the person's words found a result and only for a result of that run: `GET https://api.github.com/repos/{owner}/{repo}` (the repository: its id, whether it is archived and public), `GET .../commits/HEAD` (the commit Hanger pins), `GET .../git/trees/{commit}:{folder}?recursive=1` (that one folder's file list), and one `GET https://raw.githubusercontent.com/{owner}/{repo}/{commit}/{folder}/{path}` for each file in the folder, at most 200, four at a time. Three API calls a proposal, and the cap on the run's waiting proposals, on the queue and on a taken name are checked first, so a refused install makes none; a run makes at most four install requests. The person's own Update button (`propose_skill_update`) makes the same requests, from the app's process, about a skill Hanger installed and from the repository its install record names, and only when the person presses it: the repository and `HEAD` first (an unchanged commit stops there), then the folder's tree (a newer commit whose folder has the recorded tree stops there, before any file is asked for), then its files. The names come from the install record, not from a search; otherwise what goes out is the repository's name, the commit and the folder's paths, which the search result already named: no search words, no machine path, no skill list, no key. There is no login and no token: the requests are unauthenticated, and GitHub's unauthenticated limit is 60 API calls an hour for the IP address, which `rate_limited` reports. The User-Agent is the fixed `Hanger/<version>`, with no email, name or machine detail; redirects are never followed and nothing is sent over plain http. GitHub sees the IP address, as any web request shows it. Hanger keeps the verified files in its own data folder (`staging/`, never executed) so the card can show them, and removes them when the proposal is refused after staging; nothing reaches the skills folder until an install is approved, and approving makes no request. It is not telemetry and does not follow the usage-consent setting; no PostHog or GA4 event carries a repository, a path or a commit.

## 3. Consent Revocation Event Ordering

To ensure compliance, revoking usage consent follows a strict transactional sequence:
1. **Final Dispatch:** While `USAGE_CONSENT_ENABLED` is still `true`, dispatch `consent_changed` with `state: "off"` to the Measurement Protocol.
2. **Close Gate:** The atomic flag `USAGE_CONSENT_ENABLED` is updated to `false`, blocking all future outgoing request dispatches.
3. **Purge ID:** The `telemetry_client_id` key is deleted from the preferences database.

---

## 4. Developer Notes for Testing

> [!IMPORTANT]
> Because `option_env!` bakes secrets into the binary at compile time, dev builds compiled without variables will have telemetry permanently disabled (silently no-op). Positive-path validation testing requires compiling with environment variables set:
> ```bash
> GA4_MEASUREMENT_ID=xxx GA4_API_SECRET=yyy SENTRY_DSN=zzz cargo build
> ```

---

## Local usage counting (not telemetry)

Hanger reads Claude Code's and Codex's session files and OpenCode's database, and records which skills, MCP tools and subagents were called (`src-tauri/src/usage/`). The records go into Hanger's own database, `hanger.db`, and nothing sends them anywhere. An asset's Details and Global's "Unused in 30 days" filter read them back on this Mac; no analytics event or crash report carries them. Counting does not follow the usage-analytics consent above. It has its own switch.

### When it reads

- Nothing is read from a session file until onboarding is finished (`onboarding_complete` is `"true"`), or while counting is off. Counting is on unless it is stored off, so a new install is first read after onboarding is finished, when the first scan finishes or within a minute, whichever comes first. An install updating from a version without counting is read on the new version with no further step if it had finished onboarding.
- The switch is Settings → Data → "Count calls from session files"; the line under it says what is kept. Once it is off no further batch of calls is written, and what was already counted stays. Turning it on again also counts the calls made while it was off, as long as the engine still keeps them.
- A background thread reads what is still on disk, then follows new bytes. It sweeps when the app's background scan finishes, when `usage_counting` below changes, when a file under a session folder changes, and after a minute with none of these, with at least 5 seconds between sweeps.
- Which folders are read, and how: [scanning.md](scanning.md), "Session Files and the Access Record".

### What is counted

| Engine | Counted |
|---|---|
| Claude Code | Skills the model called, typed slash commands (a kind of their own, built-ins such as `/clear` included), MCP tool calls, subagent calls by type. Calls made inside subagents are included and marked. |
| Codex | MCP tool calls. |

A call id is stored once per engine, so a line copied into a second file does not count twice.

### What is kept

One row per call, in the `usage_event` table:

| Column | Holds |
|---|---|
| `engine` | `claude-code` or `codex` |
| `call_id` | The engine's id for the call. A typed command has none, so its id is made from its time and name. |
| `ts` | The time of the line, in unix milliseconds |
| `kind` | `skill`, `typed`, `mcp` or `agent` |
| `name` | The skill, typed command, MCP server or subagent type |
| `tool` | The MCP tool name, for an MCP call |
| `in_subagent` | Whether a subagent made the call |
| `folder` | The folder the session ran in, as the file gives it, in plain text. A path over 4096 characters is dropped. |
| `session_ref` | A blake3 hash standing for the session, made from the engine id and the session's key: the project folder name and session id for Claude Code, the rollout file name for Codex. A Claude Code file that fits no session folder is keyed by its path under the root. |

One row per session file, in `usage_source`, says how far it has been read: the engine, a blake3 hash of the file's full path (`path_hash`; the path itself is not stored), its device and inode numbers, the offset reached, its size and modification time, and `skipped`, a tally of lines that could not be read, lines over 32 MB and calls whose id or name failed its check. The two hashes are unsalted, so someone holding the database who guesses a path or a session can confirm the guess.

Message text, call arguments and call output are not stored. From a call's input, only a skill's name or a subagent's type is taken. From a typed command, only its name, and only when it is made of letters, digits, `.`, `_`, `:` and `-`. A name over 200 characters, or one with a control character, is rejected. `src-tauri/tests/usage_sweep_tests.rs` → `a_marker_in_any_other_field_never_reaches_the_store` plants a marker in the other fields and looks for it in the store. Names are stored as the session file spells them, so a private skill or server name is in the database.

Rows stay until history is cleared. Deleting a session file does not remove what was counted from it. Export settings does not include these tables, and Import settings leaves them and the keys below as they are: it rewrites only its own three tables, in place on the live store.

### Preference keys

| Key | Value |
|---|---|
| `usage_counting` | `"true"` or `"false"`. Unset is on. |
| `usage_cleared_ms` | When history was last cleared, in unix milliseconds. Unset until then. |
| `scan_access` | What the last completed scan could not read, for Settings → Permissions ([scanning.md](scanning.md)) |

### Clear call history

Settings → Data → "Clear call history" deletes every counted call and stores the time in `usage_cleared_ms` (it keeps the earlier value if that one is later). The delete runs with SQLite's `secure_delete` on, which overwrites what it deletes with zeroes in the database file. A call stamped before that time is not written again. The `usage_source` rows are kept, so how far each file was read is not lost and nothing already read is read again. Session files are not changed. If the stored time cannot be parsed, no calls are written until history is cleared again, which replaces it.

### Forked Codex sessions

A forked Codex rollout begins with its parent's history, written again. When the rollout's first line names `forked_from_id`, calls stamped earlier than 5 seconds after that line's time are not counted. This has two costs. A real MCP call made in a fork's first 5 seconds is missed. A replay that runs longer than that is read past the bound: a repeated call whose id is still stored is not counted twice, but calls you had cleared could come back.

### OpenCode's database

OpenCode keeps its sessions in one SQLite file, `~/.local/share/opencode/opencode.db`. Hanger opens it read-only and takes, from each skill or subagent tool part, the part's id, its creation time, the skill or agent name, the session id (stored only as a hash), the session's folder and whether the session is a subagent's. Never the prompt, the output, the part's content or metadata, or the tool's other arguments. Every status counts, an errored call included.

Hanger never changes the database. Opening it does what any SQLite reader of a WAL database does: it creates the `opencode.db-wal` and `opencode.db-shm` files beside it if OpenCode has not, and rewrites `-shm` on each read. Hanger's watcher ignores a change to `-shm` alone, so its own read does not start another sweep.

Not covered: `OPENCODE_DATA_DIR`, `XDG_DATA_HOME`, and any other `opencode*.db` file.

### Not counted

- Calls made on other machines, and cloud sessions that write no session file on this Mac.
- Claude Desktop. Its session folder is not read.
- Every engine other than Claude Code, Codex and OpenCode, and OpenCode's MCP calls.
- Codex skills and subagents.

If an engine renames a line type or field that Hanger looks for, those calls go uncounted and nothing reports it.

### Crash reports

With crash reporting on, a panic on the counting thread (`usage-count`) is reported with its type and stack but without its message, which could quote a session line (`before_send_sanitised`; `src-tauri/tests/leak_tests.rs` → `a_panic_on_the_counting_thread_is_reported_without_what_it_said`). The message is still printed to the app's standard error.
