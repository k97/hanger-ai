import { describe, it, expect } from "vitest";
import { parsePaste, serialiseServer } from "./pasteServer";
import type { NewServer } from "../types/newServer";

/**
 * A Registry listing fills the paste box with text (docs/plans/2026-12-01-add-server-redesign.md, 7.5), and the card
 * reads the box like any paste. So the text must read back as the very server it came from, the name included: a
 * bare command line names a server from its package, which is not always the Registry's name.
 */

const cmd = (name: string, command: string, args: string[], env: NewServer["env"] = []): NewServer => ({
  name,
  launch: { kind: "command", command, args },
  env,
  headers: [],
});
const url = (name: string, address: string, headers: NewServer["headers"] = [], transport: "streamable-http" | "sse" = "streamable-http"): NewServer => ({
  name,
  launch: { kind: "url", url: address, transport },
  env: [],
  headers,
});

function readBack(s: NewServer): NewServer {
  const r = parsePaste(serialiseServer(s));
  if (!r.ok) throw new Error(`does not read back: ${r.refusal.code} for ${serialiseServer(s)}`);
  return r.reading.server;
}

describe("serialiseServer", () => {
  it("writes a plain command as the line a person would paste", () => {
    expect(serialiseServer(cmd("context7", "npx", ["-y", "@upstash/context7-mcp"]))).toBe("npx -y @upstash/context7-mcp");
  });

  it("writes a plain address as the address", () => {
    expect(serialiseServer(url("context7", "https://mcp.context7.com/mcp"))).toBe("https://mcp.context7.com/mcp");
  });

  it("writes JSON when the line cannot carry the name, so the name survives", () => {
    const s = cmd("weather", "npx", ["-y", "@acme/forecast"]);
    expect(serialiseServer(s).startsWith("{")).toBe(true);
    expect(readBack(s)).toEqual(s);
  });

  it("writes JSON when there are variables or headers, which a line cannot say", () => {
    const withEnv = cmd("github", "npx", ["-y", "@modelcontextprotocol/server-github"], [{ key: "GITHUB_TOKEN", var: "MY_GH" }]);
    const withHeader = url("api", "https://x.example/mcp", [
      { name: "Authorization", var: "TOKEN", scheme: "bearer" },
      { name: "X-Api-Key", var: "KEY", scheme: "raw" },
    ]);
    for (const s of [withEnv, withHeader]) {
      expect(serialiseServer(s).startsWith("{")).toBe(true);
      expect(readBack(s)).toEqual(s);
    }
  });

  it("keeps arguments with spaces, quotes and flags exactly", () => {
    const samples = [
      cmd("fetch", "uvx", ["mcp-server-fetch", "--user-agent", "my agent 1.0"]),
      cmd("fetch", "uvx", ["mcp-server-fetch", "--ua", "it's"]),
      cmd("fetch", "uvx", ["mcp-server-fetch", '--q="x y"']),
      cmd("fetch", "/opt/my tools/bin/fetch", ["--root", "/tmp/a b"]),
      cmd("fetch", "node", ["server.js", "--port=8080", "-v"]),
    ];
    for (const s of samples) expect(readBack(s), JSON.stringify(s)).toEqual(s);
  });

  it("keeps an SSE address and a streamable one distinct", () => {
    for (const s of [url("a", "https://x.example/sse", [], "sse"), url("a", "https://x.example/mcp", [], "sse"), url("a", "https://x.example/sse", [], "streamable-http")]) {
      expect(readBack(s), JSON.stringify(s)).toEqual(s);
    }
  });

  it("reads back what it wrote for a few hundred servers of random shape", () => {
    let seed = 7;
    const next = () => (seed = (seed * 1103515245 + 12345) & 0x7fffffff);
    const pick = <T,>(xs: T[]) => xs[next() % xs.length];
    const words = ["a", "-y", "--flag", "x y", "it's", 'q"r', "@scope/pkg@1.2.3", "--k=v w", "/p/q", "ünï", "a;b", "$HOME", "`x`"];
    const names = ["x", "context7", "my-server", "a_b", "s1"];
    for (let i = 0; i < 300; i++) {
      const s: NewServer =
        next() % 2
          ? cmd(pick(names), pick(["npx", "uvx", "node", "/usr/local/bin/srv"]), Array.from({ length: next() % 4 }, () => pick(words)), next() % 3 ? [] : [{ key: pick(["A_B", "TOKEN"]), var: pick(["A_B", "MY_VAR"]) }])
          : url(pick(names), `https://${pick(["h", "mcp.h", "x.y"])}.example/${pick(["mcp", "sse", "v1/mcp"])}`, next() % 3 ? [] : [{ name: "X-K", var: "K1", scheme: "raw" }], pick(["streamable-http", "sse"] as const));
      expect(readBack(s), JSON.stringify(s)).toEqual(s);
    }
  });
});
