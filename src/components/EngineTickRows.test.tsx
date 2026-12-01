// @vitest-environment happy-dom
import { render, screen, fireEvent, cleanup } from "@testing-library/react";
import { describe, it, expect, afterEach, vi } from "vitest";
import EngineTickRows, { SaveIn, tickedIds } from "./EngineTickRows";
import { addLine } from "../utils/switchCopy";
import type { AddEngine, NewServerCheck } from "../types/newServer";

/**
 * "Save in" and "Add to" (docs/plans/2026-12-01-add-server-redesign.md, 7.2 and 7.3): a tick for each engine, ticked
 * when the engine can take the server, with the reason an engine can't on its row before Add. The reason is the
 * add table's line for the verdict's own code, so the row and the result row cannot say different things.
 */

afterEach(cleanup);

const ENGINES: AddEngine[] = [
  { id: "claude-code", name: "Claude Code", engineKey: "claude_code" },
  { id: "codex", name: "Codex", engineKey: "codex" },
  { id: "gemini-cli", name: "Gemini CLI", engineKey: "gemini_cli" },
  { id: "antigravity-cli", name: "Antigravity CLI", engineKey: "antigravity" },
];
const check = (takes: Record<string, string | null>): NewServerCheck => ({
  fields: [],
  findings: [],
  engines: ENGINES.map((e) => ({ engine_id: e.id, take: takes[e.id] ? { kind: "limit", code: takes[e.id] as never } : { kind: "ok" }, note: null })),
});
const FROM_REPO = check({ "claude-code": "no_entry_write", "gemini-cli": "needs_trust", "antigravity-cli": "no_entry_write" });

function renderRows(over: Partial<React.ComponentProps<typeof EngineTickRows>> = {}) {
  const onToggle = vi.fn();
  render(
    <EngineTickRows
      engines={ENGINES}
      check={FROM_REPO}
      ticked={new Set(["codex"])}
      serverName="context7"
      inRepository
      onToggle={onToggle}
      {...over}
    />,
  );
  return { onToggle };
}

describe("tickedIds", () => {
  it("ticks every engine that can take the server", () => {
    expect([...tickedIds(ENGINES, FROM_REPO, {})]).toEqual(["codex"]);
    expect([...tickedIds(ENGINES, check({}), {})]).toEqual(ENGINES.map((e) => e.id));
  });

  it("keeps a tick the person changed across a later verdict", () => {
    expect([...tickedIds(ENGINES, check({}), { codex: false })]).toEqual(["claude-code", "gemini-cli", "antigravity-cli"]);
  });

  it("clears a tick that has become limited, whatever the person chose", () => {
    expect([...tickedIds(ENGINES, FROM_REPO, { "claude-code": true })]).toEqual(["codex"]);
  });

  it("ticks nothing before there is a verdict", () => {
    expect(tickedIds(ENGINES, null, {}).size).toBe(0);
  });
});

describe("EngineTickRows", () => {
  it("draws a tick per engine, ticked where Hanger can add, and each refusal's line on its row", () => {
    renderRows();
    expect((screen.getByRole("checkbox", { name: "Codex" }) as HTMLInputElement).checked).toBe(true);
    for (const [name, id, code] of [
      ["Claude Code", "claude-code", "no_entry_write"],
      ["Gemini CLI", "gemini-cli", "needs_trust"],
      ["Antigravity CLI", "antigravity-cli", "no_entry_write"],
    ] as const) {
      const box = screen.getByRole("checkbox", { name }) as HTMLInputElement;
      expect(box.checked, id).toBe(false);
      expect(box.disabled, id).toBe(true);
      const line = screen.getByText(addLine(code, { engine: name, server: "context7", inRepository: true }));
      expect(box.getAttribute("aria-describedby")).toBe(line.id);
    }
    expect(screen.getByRole("checkbox", { name: "Codex" }).getAttribute("aria-describedby")).toBeNull();
  });

  it("the line at the machine's scope is the machine's line", () => {
    renderRows({ check: check({ codex: "url_unconfirmed" }), inRepository: false, ticked: new Set() });
    expect(screen.getByText(addLine("url_unconfirmed", { engine: "Codex", server: "context7" }))).toBeTruthy();
    expect(addLine("url_unconfirmed", { engine: "Codex", server: "context7" })).not.toBe(
      addLine("url_unconfirmed", { engine: "Codex", server: "context7", inRepository: true }),
    );
  });

  it("reports a tick the person makes", () => {
    const { onToggle } = renderRows({ check: check({}), ticked: new Set(["codex"]) });
    fireEvent.click(screen.getByRole("checkbox", { name: "Claude Code" }));
    expect(onToggle).toHaveBeenCalledWith("claude-code", true);
    fireEvent.click(screen.getByRole("checkbox", { name: "Codex" }));
    expect(onToggle).toHaveBeenCalledWith("codex", false);
  });

  it("before a verdict every row is off and none carries a reason", () => {
    renderRows({ check: null, ticked: new Set() });
    for (const e of ENGINES) expect((screen.getByRole("checkbox", { name: e.name }) as HTMLInputElement).disabled).toBe(true);
    expect(screen.queryByText(/Hanger/)).toBeNull();
  });

  it("says the engines could not be read only when that is why the list is empty", () => {
    const line = "Hanger couldn't read the engines.";
    const view = render(<EngineTickRows engines={[]} unreadable check={null} ticked={new Set()} serverName="x" inRepository={false} onToggle={vi.fn()} />);
    expect(screen.queryByText(line)).not.toBeNull();
    view.rerender(<EngineTickRows engines={ENGINES} unreadable check={null} ticked={new Set()} serverName="x" inRepository={false} onToggle={vi.fn()} />);
    expect(screen.queryByText(line)).toBeNull();
  });
});

describe("EngineTickRows, when the entry itself is refused", () => {
  // The judge refuses the entry before it looks at any engine, so every engine answers with the entry's refusal. That
  // line is about a field, and the field has its own line: the rows must not repeat it, whatever it says.
  const ALL = check({ "claude-code": "secret_in_entry", codex: "secret_in_entry", "gemini-cli": "secret_in_entry", "antigravity-cli": "secret_in_entry" });

  it("draws no line on a row, and ties each disabled tick to the one line that says why", () => {
    renderRows({ check: ALL, ticked: new Set(), inRepository: false, blockedBy: "why-all" });
    expect(screen.queryByText(addLine("secret_in_entry", { engine: "Codex", server: "context7" }))).toBeNull();
    for (const e of ENGINES) {
      const box = screen.getByRole("checkbox", { name: e.name }) as HTMLInputElement;
      expect(box.disabled, e.name).toBe(true);
      expect(box.getAttribute("aria-describedby"), e.name).toBe("why-all");
    }
  });

  it("without it, an engine's own limit is still on its row", () => {
    renderRows({ check: FROM_REPO });
    expect(screen.getByText(addLine("needs_trust", { engine: "Gemini CLI", server: "context7", inRepository: true }))).toBeTruthy();
  });
});

describe("EngineTickRows, a disabled tick reads as disabled", () => {
  // happy-dom has no paint, so this is a class-contract guard standing in for a screenshot (dev-app frames 03, 04, 06).
  it("dims the box and shows the not-allowed cursor, on the box and its label; an enabled one has neither", () => {
    renderRows();
    const off = screen.getByRole("checkbox", { name: "Gemini CLI" });
    expect(off.className).toMatch(/disabled:opacity-40/);
    expect(off.className).toMatch(/disabled:cursor-not-allowed/);
    expect(off.closest("label")?.className).toMatch(/cursor-not-allowed/);
    const on = screen.getByRole("checkbox", { name: "Codex" });
    expect(on.closest("label")?.className).toMatch(/cursor-pointer/);
    expect(on.closest("label")?.className).not.toMatch(/cursor-not-allowed/);
  });
});

describe("SaveIn", () => {
  it("is a pair of choices, Global and This repository, and reports the one picked", () => {
    const onChange = vi.fn();
    render(<SaveIn value="repository" onChange={onChange} />);
    expect(screen.getByText("Save in")).toBeTruthy();
    expect((screen.getByRole("radio", { name: "This repository" }) as HTMLInputElement).checked).toBe(true);
    fireEvent.click(screen.getByRole("radio", { name: "Global" }));
    expect(onChange).toHaveBeenCalledWith("global");
  });
});

describe("a note on a row the engine can take (A4 disagreement 3)", () => {
  const noted = (note: "variable_substituted" | null, takes: Record<string, string | null> = {}): NewServerCheck => ({
    ...check(takes),
    engines: check(takes).engines.map((v) => (v.engine_id === "claude-code" ? { ...v, note } : v)),
  });
  const LINE = "Claude Code replaces a variable in the command or an argument with its value when it starts the server.";

  it("shows the line under the row, and leaves the tick as it was", () => {
    renderRows({ check: noted("variable_substituted"), ticked: new Set(["claude-code"]), inRepository: false });
    expect(screen.getByText(LINE)).toBeTruthy();
    expect((screen.getByRole("checkbox", { name: /Claude Code/ }) as HTMLInputElement).checked).toBe(true);
    expect([...tickedIds(ENGINES, noted("variable_substituted"), {})]).toEqual(ENGINES.map((e) => e.id));
  });

  it("says nothing without a note, on a row that is limited, or when the entry itself was refused", () => {
    renderRows({ check: noted(null) });
    expect(screen.queryByText(/replaces a variable/)).toBeNull();
    cleanup();
    renderRows({ check: noted("variable_substituted", { "claude-code": "cli_not_found" }) });
    expect(screen.queryByText(/replaces a variable/)).toBeNull();
    cleanup();
    renderRows({ check: noted("variable_substituted"), blockedBy: "why" });
    expect(screen.queryByText(/replaces a variable/)).toBeNull();
  });
});

describe("the Gemini untrusted-folder line, before Add (A4 review F1)", () => {
  // The real engine id is the host's (`gemini`); the table above uses another spelling.
  const GEMINI: AddEngine = { id: "gemini", name: "Gemini CLI", engineKey: "gemini_cli" };
  const BOTH = [ENGINES[0], GEMINI];
  const LINE = "Gemini CLI lists this server as disabled in a folder it doesn't trust.";
  const verdict = (takes: Record<string, string | null> = {}): NewServerCheck => ({
    fields: [],
    findings: [],
    engines: BOTH.map((e) => ({ engine_id: e.id, take: takes[e.id] ? { kind: "limit", code: takes[e.id] as never } : { kind: "ok" }, note: null })),
  });
  const rowOf = (name: string) => screen.getByText(name).closest("div.flex-col") as HTMLElement;

  it("draws under the Gemini tick row only, at Global, while Add has not been pressed", () => {
    renderRows({ engines: BOTH, check: verdict(), ticked: new Set(["claude-code", "gemini"]), inRepository: false });
    expect(rowOf("Gemini CLI").textContent).toContain(LINE);
    expect(rowOf("Claude Code").textContent).not.toMatch(/disabled/);
    expect(screen.getAllByText(LINE).length).toBe(1);
    // It is only a line: the tick stays on and enabled.
    const box = screen.getByRole("checkbox", { name: /Gemini CLI/ }) as HTMLInputElement;
    expect(box.checked).toBe(true);
    expect(box.disabled).toBe(false);
  });

  it("sits beside the variable line when both apply, and describes the box", () => {
    const both: NewServerCheck = { ...verdict(), engines: verdict().engines.map((v) => (v.engine_id === "gemini" ? { ...v, note: "variable_substituted" as const } : v)) };
    renderRows({ engines: BOTH, check: both, ticked: new Set(["gemini"]), inRepository: false });
    const text = rowOf("Gemini CLI").textContent ?? "";
    expect(text).toContain(LINE);
    expect(text).toContain("replaces");
    const box = screen.getByRole("checkbox", { name: /Gemini CLI/ });
    expect(document.getElementById(box.getAttribute("aria-describedby")!)!.textContent).toContain(LINE);
  });

  it("says nothing in a repository, on a limited row, or when the entry itself was refused", () => {
    renderRows({ engines: BOTH, check: verdict(), inRepository: true });
    expect(screen.queryByText(LINE)).toBeNull();
    cleanup();
    renderRows({ engines: BOTH, check: verdict({ gemini: "refs_unconfirmed" }), inRepository: false });
    expect(screen.queryByText(LINE)).toBeNull();
    cleanup();
    renderRows({ engines: BOTH, check: verdict(), inRepository: false, blockedBy: "why" });
    expect(screen.queryByText(LINE)).toBeNull();
  });
});
