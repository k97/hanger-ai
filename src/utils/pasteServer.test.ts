// The paste reader, table-driven from src-tauri/tests/fixtures/paste_cases.json. The Rust half of the same
// file is src-tauri/tests/mcp_paste_cases_tests.rs: it feeds each expected NewServer to the judge. Add a
// case in the fixture and both run it.
import { describe, it, expect, vi, beforeEach } from "vitest";
import * as fs from "fs";
import * as path from "path";
import { parsePaste, suggestName, PASTE_LIMIT_BYTES, PASTE_REFUSAL_CODES } from "./pasteServer";
import { tokenize } from "./shellTokens";

vi.mock("./shellTokens", async (importOriginal) => {
  const real = await importOriginal<typeof import("./shellTokens")>();
  return { ...real, tokenize: vi.fn(real.tokenize) };
});

const fixtures = path.resolve(__dirname, "../../src-tauri/tests/fixtures");
const GHP24 = `ghp_${"a".repeat(24)}`;
// The placeholder is expanded here and in the Rust reader, so no credential-shaped text sits in the file.
const read = (name: string) => fs.readFileSync(path.join(fixtures, name), "utf8").split("<GHP24>").join(GHP24);

interface Row {
  id: string;
  input?: string;
  gen?: { repeat: string; times: number };
  refusal?: string;
  note?: string;
  expect?: {
    shape: string;
    nameFrom: string;
    server: unknown;
    dropped: { kind: string; name: string }[];
    warnings: string[];
  };
}
const rows: Row[] = JSON.parse(read("paste_cases.json")).cases;
const text = (row: Row) => (row.gen ? row.gen.repeat.repeat(row.gen.times) : (row.input as string));

describe("paste_cases.json", () => {
  it("is not emptied, and every refusal code has a row", () => {
    // The floors are the real numbers: losing a row has to be noticed. Raise them with the table.
    expect(rows.length).toBeGreaterThanOrEqual(119);
    expect(rows.filter((r) => r.expect).length).toBeGreaterThanOrEqual(75);
    expect(rows.filter((r) => r.gen).length).toBe(3);
    // The rows that carry a note (A4 disagreement 3) are the only fixture cover of Claude Code's and Gemini's reading.
    expect(rows.filter((r) => ((r as { rust?: { notes?: unknown[] } }).rust?.notes ?? []).some((n) => n !== null)).length).toBeGreaterThanOrEqual(2);
    const seen = new Set(rows.filter((r) => r.refusal).map((r) => r.refusal));
    for (const code of PASTE_REFUSAL_CODES) expect(seen.has(code), `no row refuses ${code}`).toBe(true);
    for (const code of seen) expect(PASTE_REFUSAL_CODES as readonly string[]).toContain(code);
  });

  it.each(rows)("row $id reads as the table says", (row) => {
    const got = parsePaste(text(row));
    if (row.refusal) {
      expect(got).toEqual({ ok: false, refusal: { code: row.refusal } });
      return;
    }
    const want = row.expect!;
    expect(got.ok, `row ${row.id} was refused`).toBe(true);
    if (!got.ok) return;
    const r = got.reading;
    expect(r.shape).toBe(want.shape);
    expect(r.nameFrom).toBe(want.nameFrom);
    expect(r.server).toEqual(want.server);
    expect(r.dropped).toEqual(want.dropped);
    expect(r.warnings.map((w) => w.code)).toEqual(want.warnings);
  });
});

describe("suggestName", () => {
  const vectors: { raw: string; valid: boolean; suggested: string | null }[] = JSON.parse(read("name_vectors.json")).cases;
  it("holds the shared vectors", () => {
    expect(vectors.length).toBeGreaterThanOrEqual(35);
    for (const v of vectors) {
      expect(suggestName(v.raw), JSON.stringify(v.raw)).toBe(v.suggested);
      if (v.suggested !== null) {
        expect(v.suggested).toMatch(/^[a-z0-9][a-z0-9_-]{0,63}$/);
        expect(["constructor", "prototype"]).not.toContain(v.suggested);
      }
    }
  });
});

describe("the size cap", () => {
  beforeEach(() => {
    // A block body: a returned function is run by vitest as a cleanup hook.
    vi.mocked(tokenize).mockClear();
  });

  it("refuses over 64 KiB before anything reads the text", () => {
    const parse = vi.spyOn(JSON, "parse");
    for (const times of [PASTE_LIMIT_BYTES + 1, 10 * 1024 * 1024]) {
      expect(parsePaste("a".repeat(times))).toEqual({ ok: false, refusal: { code: "too_large" } });
    }
    expect(vi.mocked(tokenize)).not.toHaveBeenCalled();
    expect(parse).not.toHaveBeenCalled();
    parse.mockRestore();
  });

  it("counts bytes, not characters", () => {
    // 21,846 euro signs are 65,538 bytes in 21,846 characters.
    expect(parsePaste("€".repeat(21846))).toEqual({ ok: false, refusal: { code: "too_large" } });
    // Exactly at the cap is read.
    const at = parsePaste("a".repeat(PASTE_LIMIT_BYTES));
    expect(at.ok || at.refusal.code !== "too_large").toBe(true);
  });
});

describe("what a paste must not leak", () => {
  const CANARY = "CANARYVALUE9f3a";
  const inputs: Record<string, string> = {
    "an env value in JSON": JSON.stringify({ command: "x", env: { K: CANARY } }),
    "a number in JSON env": JSON.stringify({ command: "x", env: { K: 4242424242 } }),
    "a header value in JSON": JSON.stringify({ url: "https://x/mcp", headers: { "X-Key": CANARY } }),
    "a Bearer value in JSON": JSON.stringify({ url: "https://x/mcp", headers: { Authorization: `Bearer ${CANARY}` } }),
    "a default in a reference": JSON.stringify({ command: "x", env: { K: `\${K:-${CANARY}}` } }),
    "a value under an unknown field": JSON.stringify({ command: "x", apiKey: CANARY, nested: { token: CANARY } }),
    "an inline env word": `K=${CANARY} npx -y x`,
    "a docker env flag": `docker run -e K=${CANARY} img`,
    "a docker env flag, long form": `docker run --env=K=${CANARY} img`,
    "a docker env flag in JSON args": JSON.stringify({ command: "docker", args: ["run", "-e", `K=${CANARY}`, "img"] }),
    "a docker env flag in JSON args, joined": JSON.stringify({ command: "podman", args: ["run", `--env=K=${CANARY}`, "img"] }),
    "a docker env flag in a CLI JSON": `claude mcp add-json db '${JSON.stringify({ command: "docker", args: ["run", "-eK=" + CANARY, "img"] })}'`,
    "a CLI env flag": `claude mcp add -e K=${CANARY} db -- npx -y x`,
    "a CLI header flag": `claude mcp add --transport http s https://x/mcp -H "X-Key: ${CANARY}"`,
    "a CLI Bearer header": `claude mcp add --transport http s https://x/mcp -H "Authorization: Bearer ${CANARY}"`,
    "a deeplink config": `cursor://a/mcp/install?name=x&config=${encodeURIComponent(btoa(JSON.stringify({ command: "x", env: { K: CANARY } })))}`,
  };
  it.each(Object.entries(inputs))("%s never comes back", (_label, input) => {
    const got = parsePaste(input);
    expect(got.ok, JSON.stringify(got)).toBe(true);
    expect(JSON.stringify(got)).not.toContain(CANARY);
    expect(JSON.stringify(got)).not.toContain("4242424242");
  });
});

describe("a pasted object cannot reach the prototype", () => {
  it("leaves Object.prototype alone", () => {
    for (const doc of [
      '{"__proto__":{"command":"x","polluted":"yes"}}',
      '{"mcpServers":{"__proto__":{"command":"x","polluted":"yes"}}}',
      '{"command":"x","__proto__":{"polluted":"yes"}}',
      '{"command":"x","env":{"__proto__":"yes"}}',
      '{"command":"x","constructor":{"prototype":{"polluted":"yes"}}}',
    ]) {
      parsePaste(doc);
      expect(Object.keys(Object.prototype)).toEqual([]);
      expect(({} as Record<string, unknown>).polluted).toBeUndefined();
      expect(({} as Record<string, unknown>).command).toBeUndefined();
    }
  });
});

describe("docker layouts (docker_env_cases.json)", () => {
  interface Layout {
    id: string;
    command: string;
    args: string[];
    literal: boolean;
    out_args: string[];
    env: { key: string; var: string }[];
    dropped: string[];
  }
  const layouts: Layout[] = JSON.parse(read("docker_env_cases.json")).cases;

  it("is not emptied", () => {
    expect(layouts.length).toBeGreaterThanOrEqual(37);
    expect(layouts.filter((l) => l.literal).length).toBeGreaterThanOrEqual(24);
    expect(layouts.filter((l) => !l.literal).length).toBeGreaterThanOrEqual(13);
  });

  it.each(layouts)("layout $id: the value goes, the name stays", (l) => {
    const got = parsePaste(JSON.stringify({ command: l.command, args: l.args }));
    expect(got.ok, JSON.stringify(got)).toBe(true);
    if (!got.ok) return;
    const launch = got.reading.server.launch;
    expect(launch.kind === "command" ? launch.args : null).toEqual(l.out_args);
    expect(got.reading.server.env).toEqual(l.env);
    expect(got.reading.dropped).toEqual(l.dropped.map((name) => ({ kind: "env_value", name })));
    // No value is left anywhere in the reading.
    expect(JSON.stringify(got)).not.toMatch(/A=v|B=w/);
  });
});
