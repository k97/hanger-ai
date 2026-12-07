# Hanger AI

An interface for the agent harness — the skills, rules, subagents and MCP
servers that decide what your engines can actually do. Hanger is a local-first
macOS app that shows what each engine loads and lets you change it, with an
Undo behind each switch, added server and skill install. It walks the
directories your engines read from, records what it finds in a local SQLite
store, and adds two facts nothing on disk keeps — which engines reach each
asset and through which path, and how far past your global store it has
spread. A model can propose a change, and nothing it proposes applies until
you approve it.

Why the harness needs an interface: [Hanger](https://www.rkarthik.co/work/hanger).
How this app models it: [docs/harness.md](docs/harness.md).

![IMAGE — main inventory view]

## Quick start

```mermaid
flowchart LR
    A["bun install"] --> B["bun run tauri dev"]
    B --> C["Vite on :8397<br/>Tauri webview"]
    C --> D["npx vitest run<br/>cargo test<br/>bunx tsc --noEmit<br/>gitleaks detect"]
```

```bash
bun install            # frontend dependencies
bun run tauri dev      # the app, Vite pinned to port 8397
bun run tauri build    # production bundle
```

The port is pinned with `strictPort` because Tauri loads it by absolute URL —
a floating port breaks `tauri dev`. Prerequisites, environment variables and
storage locations: [docs/setup.md](docs/setup.md).

To let an engine's model ask Hanger about your harness, add Hanger's own MCP
server to it: [docs/mcp-server.md](docs/mcp-server.md).

## How it works

A scan writes rows. Reach and link state are not among them — those are
worked out again every time you look.

```mermaid
sequenceDiagram
    participant D as Engine directories
    participant W as Walk
    participant S as SQLite
    participant R as Read-time derivation
    participant U as Webview

    D->>W: ~/.claude, ~/.codex, a project's own .claude/
    Note over W: .gitignore respected<br/>node_modules and credentials never read
    W->>S: assets, roots, engines, links
    Note over S: scan://progress, then scan://complete
    U->>R: get_inventory, get_asset_annotations
    R->>S: stored rows
    R->>D: stat the destination
    R-->>U: reach, and link state
    Note over R: link state is never stored —<br/>linked, drifted or dangling is<br/>recomputed on every read
```

The `links` table has a `mechanism` column and no `state` column. Whether a
link is linked, drifted or dangling is recomputed from the filesystem each
time it is read, so a file you change outside Hanger is never reported from a
cache.

Hanger changes things too. A switch, Add server and a skill install can each
be undone. An engine's config file is backed up first, replaced in
one step and read back. Claude Code's servers change through its own `claude`
command, a skill switch is a rename, and an install ends in one. A model can
propose a change through Hanger's own MCP server, and so can Hanger's Agent,
but neither applies it: approving is a command only the webview calls. What
that server answers and files is in
[docs/mcp-server.md](docs/mcp-server.md).

Hanger also counts calls from Claude Code's and Codex's session files and from
OpenCode's database, once onboarding is finished and until you turn it off. In
its local database it keeps names, ids, times, whether a subagent made the call
and the folder the session ran in, and no message text, arguments or output. An
asset's Details and Global's "Unused in 30 days" filter show the counts.
Settings → Data turns counting off and clears the history. What is read, kept and
left out: [docs/telemetry.md](docs/telemetry.md).

The model this encodes — ownership is exclusive, reach is not — is
[docs/harness.md](docs/harness.md). The walk itself, including what it refuses
to open, is [docs/scanning.md](docs/scanning.md).

## Architecture

```mermaid
graph TD
    subgraph WV["Webview · React 19 + TypeScript"]
        C["components/"]
        ST["one string state<br/>selectedSidebarItem · no router"]
    end
    subgraph IPC["Tauri IPC"]
        CMD["commands"]
        EV["scan://progress<br/>scan://complete<br/>scan://error"]
    end
    subgraph RS["Rust core"]
        SC["scanner"]
        MCP["mcp/ subsystem"]
        AN["annotations · provenance"]
        PR["preferences"]
    end
    subgraph DATA["Local only"]
        DB[("SQLite · bundled rusqlite")]
        FS["engine directories<br/>read, and written only<br/>when you change something"]
    end

    C --> ST
    ST --> CMD
    EV --> ST
    CMD --> SC
    CMD --> MCP
    CMD --> AN
    CMD --> PR
    SC --> DB
    MCP --> DB
    AN --> DB
    PR --> DB
    SC --> FS
    AN --> FS
```

<!-- hanger:ipc:start -->

The webview reaches the Rust core through 106 Tauri commands, and hears from it through events.

<!-- hanger:ipc:end -->

Views switch on one string of state rather than a router. Counts come from the
backend and never the webview: `count_assets` is the single source for every
figure on screen, and
[no-frontend-counting](src/__tests__/no-frontend-counting.test.ts) fails any
`.length` that reimplements it.

Schema changes are `PRAGMA user_version` migrations in
`preferences.rs::init_db` — no `.sql` files, no migration directory, and
`src-tauri/tests/store_migration_tests.rs` pins every version.

## What Hanger looks for

Hanger recognises these on any machine. Nothing below is sampled from one —
the lists come from tables compiled into the binary, so they are the same
wherever it runs. What it finds on *your* machine is what the app shows you
after a scan.

<!-- hanger:coverage:start -->

**Engines with directories of their own (12).** Claude Code, Codex, Gemini CLI, Antigravity CLI, Kiro, Trae, OpenCode, Amp, Zed, Roo Code, Kilo Code and Cline.

**MCP hosts (17).** Claude Code, Codex, Gemini CLI, Antigravity CLI, Claude Desktop, VS Code, Cursor, Devin Desktop, Zed, Claude.ai, Kiro, Trae, OpenCode, Amp, Roo Code, Kilo Code and Cline.

<!-- hanger:coverage:end -->

Assets come in four kinds — skills, rules, subagents and MCP servers. Why
those four and not others: [docs/harness.md](docs/harness.md).

Engines and hosts are separate lists because they answer different questions.
A host is not always an engine: Claude Desktop and VS Code declare MCP servers
without owning skills or rules. Ownership and reach are separate too, and the
distinction matters before changing either table.

The lists are generated from the tables that define them, never typed.
Regenerate with `bun run src/__tests__/readmeCounts.ts`.

## Testing

Four gates, run from the repo root. A result is only valid for the tree at the
moment it ran.

```bash
npx vitest run                  # frontend suite
cd src-tauri && cargo test      # backend suite
bunx tsc --noEmit               # types
gitleaks detect --source .      # and --no-git -c .gitleaks.toml
```

<!-- hanger:tests:start -->

329 frontend test files under `src/`, and 131 Rust integration test files under `src-tauri/tests/`.

<!-- hanger:tests:end -->

Beyond the suites, a class of tests guards the repository's own rules. Each
fails the build rather than leaving a comment for someone to notice.

| Guard | Forbids |
|---|---|
| [no-frontend-counting](src/__tests__/no-frontend-counting.test.ts) | Counting in the webview. Counts come from `count_assets`. |
| [no-off-token-styles](src/__tests__/no-off-token-styles.test.ts) | Raw hex, Tailwind colour and radius scales, retired tokens. |
| [no-blocking-dialogs](src/__tests__/no-blocking-dialogs.test.ts) | `window.confirm`, `alert` and `prompt` anywhere in `src/`. |
| [type-roles](src/__tests__/type-roles.test.ts) | Re-declaring a text role instead of importing it. |
| [brand-coverage](src/__tests__/brand-coverage.test.ts) | An engine or host the backend can name with no mark drawn for it. |
| [design-system-coverage](src/__tests__/design-system-coverage.test.ts) | A component with no specimen on the Design system page. |
| [readme-sync](src/__tests__/readme-sync.test.ts) | This README drifting from the code it describes. |

## Design decisions

Seven choices a change could break without any test obviously failing. Six of
them are set out, each with the code that makes it true, in
[.claude/rules/invariants.md](.claude/rules/invariants.md). "The model
proposes; only you apply" is not, and is pinned by the tests it names.

> **Counts come from the backend.** One function, `count_assets`, is the
> source for every count on screen. A `.length` over a filtered array in the
> webview is a counting implementation, and is rejected.

> **Link state is derived at read time.** There is no cached `state` column.
> Linked, drifted or dangling is recomputed from the filesystem on every read.

> **Schema changes are `PRAGMA user_version` migrations.** No `.sql` files, no
> migration directory. The tests pin every version.

> **Styling is semantic tokens only.** No raw hex, no `text-red-500`. The
> token set is [.claude/DESIGN.md](.claude/DESIGN.md).

> **No blocking webview dialogs.** Native dialogs are allowed, and aliased at
> the import so call sites stay distinguishable.

> **The model proposes; only you apply.** A model, Hanger's own Agent
> included, files proposals and changes nothing itself. Approving one is a
> command only the webview calls. A scan of `src/agent/` fails the build if it
> contains `approve::` (`vendor_cli_boundary_tests.rs`), and the verbs the
> Agent may file are an allow-list that `src-tauri/tests/agent_mode_tests.rs`
> pins.

> **Asset reaping is off by default.** It caused data loss twice, when
> transient unmounts and interrupted walks made live assets look stale.
> Enabling it is at your own risk:
>
> ```bash
> HANGER_ENABLE_REAP=1 /Applications/Hanger\ AI.app/Contents/MacOS/Hanger\ AI
> ```

## Installation

Download the latest `.dmg` from the
[Releases](https://github.com/k97/hanger-ai/releases) page, open the disk
image, and drag Hanger AI into your Applications folder. It is a universal
binary — Apple silicon and Intel.

## Platform support

macOS only, deliberately, until the app is stable and usable on one platform.
Adding one is not a matter of relaxing a `cfg`: what actually assumes macOS
today, and what a second platform would need, is
[docs/platforms.md](docs/platforms.md).

Licensed under the [MIT License](LICENSE).
