// The Add server screen's refusal lines: one string for every code an add or its Undo can refuse with, each
// literally true of the code that emits it (the table is in docs/plans/2026-12-01-add-server-redesign.md, 4.3).
import { describe, it, expect } from "vitest";
import * as fs from "fs";
import * as path from "path";
import { block, read, ROOT } from "../__tests__/rustTables";
import { ADD_LINES, NOTE_LINES, addLine, addRefusalLine, failureLine, type AddCode } from "./switchCopy";

const names = (inRepository: boolean) => ({ engine: "Engine X", server: "srv", inRepository });

/** `mcp::switch::ops::ADD_CODES`, read as text between its brackets. */
function rustAddCodes(): string[] {
  const body = block(read("src-tauri/src/mcp/switch/ops.rs"), "pub const ADD_CODES", "];", "addLines.test");
  return [...body.matchAll(/"([a-z_]+)"/g)].map((m) => m[1]);
}

/** `mcp::switch::ops::NOTE_CODES`: the warnings an engine's row can carry beside "Add". Not refusals, so not `ADD_CODES`. */
function rustNoteCodes(): string[] {
  const body = block(read("src-tauri/src/mcp/switch/ops.rs"), "pub const NOTE_CODES", "];", "addLines.test");
  return [...body.matchAll(/"([a-z_]+)"/g)].map((m) => m[1]);
}

describe("NOTE_LINES", () => {
  it("has exactly one string for each code the backend says a row can be noted with, and none of them is an add code", () => {
    const codes = rustNoteCodes();
    expect(codes).toEqual(["variable_substituted"]);
    expect(Object.keys(NOTE_LINES).sort()).toEqual([...codes].sort());
    for (const code of codes) expect(Object.keys(ADD_LINES), code).not.toContain(code);
  });

  it("names the engine it is given and no other, and quotes no variable", () => {
    expect(NOTE_LINES.variable_substituted(names(false))).toBe("Engine X replaces a variable in the command or an argument with its value when it starts the server.");
  });
});

describe("ADD_LINES", () => {
  it("has exactly one string for each code the backend says an add can refuse with", () => {
    const codes = rustAddCodes();
    expect(codes.length).toBe(27);
    expect(Object.keys(ADD_LINES).sort()).toEqual([...codes].sort());
  });

  it("answers a line for every code, at both scopes, through the one lookup", () => {
    for (const code of rustAddCodes() as AddCode[]) {
      for (const repo of [false, true]) {
        const line = addLine(code, names(repo));
        expect(line, `${code} (repository ${repo})`).not.toBe("");
        expect(line).toBe(ADD_LINES[code](names(repo)));
        // A code the webview does not know must not be quoted back to the person.
        expect(line).not.toContain(code);
      }
    }
  });

  it("names no engine but the one it is given", () => {
    for (const code of rustAddCodes() as AddCode[]) {
      for (const repo of [false, true]) {
        const line = addLine(code, names(repo)).split("Engine X").join("");
        expect(line, code).not.toMatch(/claude|codex|gemini|antigravity/i);
      }
    }
  });

  it("says where it differs by scope, and only where the code differs by scope", () => {
    const scoped = rustAddCodes().filter((c) => addLine(c as AddCode, names(false)) !== addLine(c as AddCode, names(true)));
    expect(scoped.sort()).toEqual(["already_there", "no_entry_write", "unparseable", "url_unconfirmed"]);
  });

  it("does not claim what a refusal does not know", () => {
    // `url_unconfirmed` says what Hanger has confirmed, never what the engine supports.
    expect(addLine("url_unconfirmed", names(true))).toMatch(/hasn't confirmed/);
    expect(addLine("url_unconfirmed", names(true))).not.toMatch(/only|can't|doesn't take/i);
    // `needs_trust` says what Hanger read, not what the engine believes.
    expect(addLine("needs_trust", names(true))).toMatch(/Hanger doesn't see Engine X trusting this repository/);
    // `already_there` and the switch's "kept its copy" are different claims: nothing is kept by an add.
    expect(addLine("already_there", names(false))).not.toMatch(/kept|copy/i);
    // `url_has_query` is also what `sanitise_url` cutting at an @ earns (review finding 4): the line names
    // all three, and does not say the URL ends in a query string.
    const query = addLine("url_has_query", names(false));
    expect(query).toMatch(/query/);
    expect(query).toMatch(/fragment/);
    expect(query).toMatch(/@/);
    expect(query).not.toMatch(/ends in/);
    // `unparseable` is also an unreadable file (permissions, a folder in its place, bytes that are not text):
    // it does not send the person to an editor only.
    for (const repo of [false, true]) {
      expect(addLine("unparseable", names(repo))).toMatch(/permission/i);
      expect(addLine("unparseable", names(repo))).not.toMatch(/editor/i);
    }
    // `url_transport_unsupported` is Hanger's own rule: codex-cli 0.172.0 took `--url .../sse` and stored it as
    // streamable HTTP (A4 disagreement 4), so no line says the engine refuses or can't read SSE.
    for (const line of [addLine("url_transport_unsupported", names(false)), failureLine("url_transport_unsupported", names(false))]) {
      expect(line).toMatch(/^Hanger won't add an SSE server to Engine X\./);
      expect(line).not.toMatch(/Engine X (can't|won't|refuses|doesn't)/);
    }
    // `would_not_come_back` and `not_verified` are Claude Code's own command's: neither says "left it on".
    expect(addLine("would_not_come_back", names(false))).not.toMatch(/left it on/i);
  });
});

describe("the add screen reads its lines from ADD_LINES alone", () => {
  const SWITCH_LOOKUPS = /\b(failureLine|FAILURE_LINES|addFailureLine|READ_ONLY_LINES)\b/;

  it("ADD_LINES does not read the switch's table", () => {
    const source = read("src/utils/switchCopy.ts");
    const table = block(source, "export const ADD_LINES", "\n};\n", "addLines.test");
    expect(table).not.toMatch(SWITCH_LOOKUPS);
  });

  // The files of the new screen as the plan names them; the ones that do not exist yet are checked when they
  // do. Two exist today (the reader and its tokenizer), so the loop cannot run over nothing.
  const SCREEN = [
    "src/utils/pasteServer.ts",
    "src/utils/shellTokens.ts",
    "src/components/PasteBox.tsx",
    "src/components/ReadBackCard.tsx",
    "src/components/EngineTickRows.tsx",
    "src/components/ResultRows.tsx",
    "src/hooks/useAddServer.ts",
  ];

  it("no file of the add screen imports the switch's lines", () => {
    const present = SCREEN.filter((f) => fs.existsSync(path.join(ROOT, f)));
    expect(present.length).toBeGreaterThanOrEqual(2);
    for (const file of present) expect(read(file), file).not.toMatch(SWITCH_LOOKUPS);
  });
});

describe("addRefusalLine", () => {
  const N = { engine: "Codex", server: "alpha", inRepository: true };

  it("gives a code the add table has that table's line, not the switch table's", () => {
    expect(addRefusalLine("not_undoable", N)).toBe(addLine("not_undoable", N));
    expect(addRefusalLine("not_undoable", N)).not.toBe(failureLine("not_undoable", N));
  });

  it("gives a code only a switch has the switch table's line, and does not throw", () => {
    // `wrong_engine` and `source_has_values` are the two failures no add returns (they are not AddCode).
    for (const code of ["wrong_engine", "source_has_values"]) {
      expect(Object.prototype.hasOwnProperty.call(ADD_LINES, code)).toBe(false);
      expect(addRefusalLine(code, N)).toBe(failureLine(code, N));
    }
  });

  it("gives a code nobody knows the generic line, and never the code or an inherited property", () => {
    for (const code of ["", "nonsense_code", "toString", "constructor", "__proto__"]) {
      expect(addRefusalLine(code, N)).toBe("Hanger couldn't make that change. Nothing was changed.");
    }
  });
});
