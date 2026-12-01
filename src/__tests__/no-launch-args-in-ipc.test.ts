import { describe, it, expect } from "vitest";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";

/**
 * `Tool.args` is `#[serde(skip_serializing)]`, so it is absent from every IPC
 * payload and any read yields `undefined`. The Rust test in
 * `src-tauri/tests/ipc_boundary_tests.rs` asserts that property directly.
 *
 * This is the second line: it catches a frontend that starts reaching for raw
 * launch arguments again, which would now fail silently — `undefined` joins to
 * an empty string rather than throwing, so the bug would be a missing launch
 * rather than a crash.
 *
 * Any property read of `args` — `t.args`, `matches[0].args`,
 * `(row as ToolRow).args`. The negative lookbehind excludes `...args`, which is
 * a rest parameter, not a property read; `src/App.tsx`'s console wrappers use
 * it legitimately.
 *
 * An earlier version of this pattern required a bare identifier immediately
 * before the dot, which silently missed `matches[0].args` — the exact line this
 * guard was written to prevent. It would have shipped green.
 */
const OFFENDERS: RegExp[] = [
  /(?<!\.)\.\s*args\b/,
  // A bracketed read: row["args"].
  /\[\s*["']args["']\s*\]/,
  // A destructure: const { args } = row, const { a, args: x } = row, ({ args }) => ...
  /\{[^{}]*(?<![.\w])args\b[^{}]*\}\s*(=(?!=)|\)\s*=>|[:)]\s*[\w<{(])/,
];

/**
 * A reasoned exception, matched on file and trimmed line text. A stale entry
 * fails, like `no-frontend-counting.test.ts`'s.
 */
const ALLOWLIST: { file: string; line: string; reason: string }[] = [
  {
    file: "src/components/AddServerForm.tsx",
    line: 'return launch?.kind === "command" ? launch.args.join("\\n") : "";',
    reason:
      "NewServer.launch.args is serialised (entry.rs NewServer derives Serialize); the guard protects Tool.args, which is skip_serializing",
  },
  {
    file: "src/components/ReadBackCard.tsx",
    line: 'return [launch.command, ...launch.args].map(word).join(" ");',
    reason:
      "The read-back card shows the launch of the NewServer the person is adding, as one line, so the whole line is in front of them before it is written; NewServer.launch.args is serialised, and Tool.args, which this guard protects, is a different field",
  },
  {
    file: "src/utils/pasteServer.ts",
    line: 'const argsOf = (launch: NewServer["launch"]): string[] => (launch.kind === "command" ? launch.args : []);',
    reason:
      "The paste reader reads the arguments of the NewServer it has just built from the person's own paste; NewServer.launch.args is serialised, and Tool.args, which this guard protects, is a different field",
  },
  {
    file: "src/utils/pasteServer.ts",
    line: 'const listed = own(entry, "args") ? entry.args : undefined;',
    reason:
      "Reads the args of the JSON entry the person pasted, which is the input of the reader, not a Tool or registration row",
  },
];

function sources(dir: string, out: string[] = []): string[] {
  for (const entry of readdirSync(dir)) {
    const full = join(dir, entry);
    if (statSync(full).isDirectory()) {
      sources(full, out);
    } else if (/\.tsx?$/.test(entry) && !/\.test\.tsx?$/.test(entry)) {
      out.push(full);
    }
  }
  return out;
}

describe("raw launch arguments never reach the frontend", () => {
  const hits: { file: string; line: string; text: string }[] = [];
  for (const file of sources("src")) {
    readFileSync(file, "utf8").split("\n").forEach((line, i) => {
      if (OFFENDERS.some((re) => re.test(line))) hits.push({ file, line: String(i + 1), text: line.trim() });
    });
  }
  const allowed = (h: { file: string; text: string }) =>
    ALLOWLIST.some((a) => a.file === h.file && a.line === h.text);

  it("no source reads .args off a tool or registration row", () => {
    expect(hits.filter((h) => !allowed(h)).map((h) => `${h.file}:${h.line}: ${h.text}`)).toEqual([]);
  });

  it("every allowlist entry still matches a line", () => {
    const stale = ALLOWLIST.filter((a) => !hits.some((h) => h.file === a.file && h.text === a.line));
    expect(stale.map((a) => `${a.file}: ${a.line}`)).toEqual([]);
  });
});
