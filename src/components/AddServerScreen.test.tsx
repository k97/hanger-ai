// @vitest-environment happy-dom
import { render, screen, fireEvent, cleanup, act } from "@testing-library/react";
import { describe, it, expect, afterEach, beforeEach, vi } from "vitest";
import AddServerScreen, { type AddScreenApi } from "./AddServerScreen";
import { PASTE_EXAMPLES, PASTE_REFUSAL_LINES, FIELD_LINES } from "../utils/addScreenCopy";
import { addLine } from "../utils/switchCopy";
import type { SwitchReply } from "../types/engineContext";
import type { AddEngine, NewServer, NewServerCheck } from "../types/newServer";

/**
 * The Add server screen, the states of the plan's 7.3 that come before Add (docs/plans/2026-12-01-add-server-redesign.md):
 * 1 empty, 2 a command from a repository, 3 JSON from Global, 4 a URL, 5 no engine can take it, 6 a refusal under
 * its field, 9 a refused paste, 10 checking, 11 the engines cannot be read; and what Add sends.
 */

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args) }));

const ENGINES: AddEngine[] = [
  { id: "claude-code", name: "Claude Code", engineKey: "claude_code" },
  { id: "codex", name: "Codex", engineKey: "codex" },
  { id: "gemini-cli", name: "Gemini CLI", engineKey: "gemini_cli" },
  { id: "antigravity-cli", name: "Antigravity CLI", engineKey: "antigravity" },
];
const reply = (id: string): SwitchReply => ({ context: {} as SwitchReply["context"], receipt_id: `r-${id}`, undoable: true });

type Take = Record<string, string | null>;
let takes: Take;
let fields: NewServerCheck["fields"];
let checkImpl: AddScreenApi["check"];
const api = (): AddScreenApi & { check: ReturnType<typeof vi.fn>; add: ReturnType<typeof vi.fn> } => ({
  check: vi.fn((server: NewServer, project?: string, copyFrom?: string) => checkImpl(server, project, copyFrom)),
  add: vi.fn(async (id: string) => reply(id)),
  undo: vi.fn(async (id: string) => reply(id)),
});
const answer = (): NewServerCheck => ({
  fields,
  findings: [],
  engines: ENGINES.map((e) => ({ engine_id: e.id, take: takes[e.id] ? { kind: "limit", code: takes[e.id] as never } : { kind: "ok" }, note: null })),
});

beforeEach(() => {
  invoke.mockReset();
  takes = {};
  fields = [];
  checkImpl = async () => answer();
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

function renderScreen(over: Partial<React.ComponentProps<typeof AddServerScreen>> = {}) {
  const a = api();
  const onCancel = vi.fn();
  const onAdded = vi.fn();
  render(<AddServerScreen engines={ENGINES} api={a} onAdded={onAdded} onCancel={onCancel} {...over} />);
  return { api: a, onCancel, onAdded };
}
const box = () => screen.getByLabelText("Paste a command, URL or JSON") as HTMLTextAreaElement;
/** What a person's paste does: the clipboard event, then the box's own change. */
function paste(text: string) {
  fireEvent.paste(box(), { clipboardData: { getData: () => text } });
  fireEvent.change(box(), { target: { value: text } });
}
const addButton = () => screen.getByRole("button", { name: "Add" }) as HTMLButtonElement;
const REPO_TAKES: Take = { "claude-code": "no_entry_write", "gemini-cli": "needs_trust", "antigravity-cli": "no_entry_write" };
const GITHUB_JSON = `{"mcpServers":{"github":{"command":"npx","args":["-y","@modelcontextprotocol/server-github@1.0.0"],"env":{"GITHUB_PERSONAL_ACCESS_TOKEN":"<your-token>"}}}}`;

describe("1 empty", () => {
  it("draws the box and nothing that depends on a read: no card, no Save in, no engines, Add off", () => {
    renderScreen({ repository: { path: "/repo" } });
    expect(box().value).toBe("");
    expect(screen.queryByText("Save in")).toBeNull();
    expect(screen.queryByText("Add to")).toBeNull();
    expect(screen.queryByLabelText("Name")).toBeNull();
    expect(addButton().disabled).toBe(true);
    expect(screen.getByRole("button", { name: "Cancel" })).toBeTruthy();
  });
});

describe("2 a command, from a repository", () => {
  it("saves in the repository, asks the judge about the repository, and ticks only what can take it", async () => {
    takes = REPO_TAKES;
    const { api: a } = renderScreen({ repository: { path: "/repo" } });
    paste("npx -y @upstash/context7-mcp");
    expect(await screen.findByText("Hanger read a command server.")).toBeTruthy();
    expect((screen.getByRole("radio", { name: "This repository" }) as HTMLInputElement).checked).toBe(true);
    expect(a.check).toHaveBeenCalledWith(expect.objectContaining({ name: "context7" }), "/repo", undefined);
    expect(((await screen.findByRole("checkbox", { name: "Codex" })) as HTMLInputElement).checked).toBe(true);
    expect((screen.getByRole("checkbox", { name: "Gemini CLI" }) as HTMLInputElement).checked).toBe(false);
    expect(screen.getByText(addLine("needs_trust", { engine: "Gemini CLI", server: "context7", inRepository: true }))).toBeTruthy();
    expect(screen.getByText("Adds to Codex.")).toBeTruthy();
    expect(addButton().disabled).toBe(false);
  });

  it("does not move to Global by itself when nothing fits the repository (5), and offers the one click", async () => {
    takes = { ...REPO_TAKES, codex: "url_unconfirmed" };
    const { api: a } = renderScreen({ repository: { path: "/repo" } });
    paste(PASTE_EXAMPLES.url);
    expect(await screen.findByText("No engine can take this server in this repository.")).toBeTruthy();
    expect(addButton().disabled).toBe(true);
    takes = {};
    fireEvent.click(screen.getByRole("button", { name: "Save in Global" }));
    expect((screen.getByRole("radio", { name: "Global" }) as HTMLInputElement).checked).toBe(true);
    await screen.findByText("Adds to Claude Code, Codex, Gemini CLI and Antigravity CLI.");
    expect(a.check).toHaveBeenLastCalledWith(expect.anything(), undefined, undefined);
  });
});

describe("3 JSON, from Global", () => {
  it("has no Save in, names the kept variable, ticks what can take it, and sends no pasted value anywhere", async () => {
    takes = { "gemini-cli": "refs_unconfirmed", "antigravity-cli": "refs_unconfirmed" };
    const { api: a } = renderScreen();
    paste(GITHUB_JSON.replace("<your-token>", "canary-77c1"));
    expect(await screen.findByText("Adds to Claude Code and Codex.")).toBeTruthy();
    expect(screen.queryByText("Save in")).toBeNull();
    expect((screen.getByLabelText("Variable") as HTMLInputElement).value).toBe("GITHUB_PERSONAL_ACCESS_TOKEN");
    expect(screen.getByText(addLine("refs_unconfirmed", { engine: "Gemini CLI", server: "github" }))).toBeTruthy();
    expect(JSON.stringify([a.check.mock.calls, a.add.mock.calls, invoke.mock.calls])).not.toContain("canary-77c1");
    expect(JSON.stringify(a.check.mock.calls)).not.toContain(GITHUB_JSON.slice(0, 20));
  });
});

describe("4 a URL", () => {
  it("shows where it connects, as text, with an Add header button", async () => {
    renderScreen();
    paste(PASTE_EXAMPLES.url);
    expect(await screen.findByText("Hanger read a remote server.")).toBeTruthy();
    expect(screen.getByText("Connects to")).toBeTruthy();
    expect(screen.getByRole("button", { name: "Add header" })).toBeTruthy();
    expect(document.querySelector("a")).toBeNull();
  });
});

describe("6 a refusal under its field", () => {
  it("puts the judge's line under the variable and keeps Add off", async () => {
    fields = [{ field: "env.0.key", code: "secret_in_entry" }];
    renderScreen();
    paste(GITHUB_JSON);
    expect(await screen.findByText(FIELD_LINES.secretVariable)).toBeTruthy();
    expect(addButton().disabled).toBe(true);
  });
});

describe("9 a refused paste", () => {
  it("shows the parser's line under the box, no card, and asks the judge nothing", async () => {
    const { api: a } = renderScreen();
    paste("cd x && npx y");
    expect(await screen.findByText(PASTE_REFUSAL_LINES.shell_syntax!)).toBeTruthy();
    expect(screen.queryByLabelText("Name")).toBeNull();
    expect(a.check).not.toHaveBeenCalled();
  });

  it("a paste over the limit is never stored and never asked about", () => {
    const { api: a } = renderScreen();
    fireEvent.paste(box(), { clipboardData: { getData: () => "a".repeat(70_000) } });
    expect(box().value).toBe("");
    expect(screen.getByText(PASTE_REFUSAL_LINES.too_large!)).toBeTruthy();
    expect(a.check).not.toHaveBeenCalled();
  });
});

describe("10 checking, and the five seconds", () => {
  it("says it is checking and keeps Add off until the verdict lands", async () => {
    let settle!: (c: NewServerCheck) => void;
    checkImpl = () => new Promise((res) => (settle = res));
    renderScreen();
    paste("npx -y @upstash/context7-mcp");
    expect(await screen.findByText("Checking what each engine takes.")).toBeTruthy();
    expect(addButton().disabled).toBe(true);
    await act(async () => settle(answer()));
    expect(screen.queryByText("Checking what each engine takes.")).toBeNull();
    expect(addButton().disabled).toBe(false);
  });

  it("a verdict not answered in five seconds says so and leaves Add off", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    checkImpl = () => new Promise(() => {});
    renderScreen();
    paste("npx -y @upstash/context7-mcp");
    await act(async () => void (await vi.advanceTimersByTimeAsync(5_000)));
    expect(screen.getByText("Hanger couldn't check the engines.")).toBeTruthy();
    expect(addButton().disabled).toBe(true);
  });

  it("checks again when the window regains focus", async () => {
    const { api: a } = renderScreen();
    paste("npx -y @upstash/context7-mcp");
    await screen.findByText("Adds to Claude Code, Codex, Gemini CLI and Antigravity CLI.");
    expect(a.check).toHaveBeenCalledTimes(1);
    await act(async () => void window.dispatchEvent(new Event("focus")));
    await vi.waitFor(() => expect(a.check).toHaveBeenCalledTimes(2));
  });
});

describe("11 the engines cannot be read", () => {
  it("says so in the engines' place and keeps Add off", async () => {
    renderScreen({ engines: [], enginesUnreadable: true });
    paste("npx -y @upstash/context7-mcp");
    expect(await screen.findByText("Hanger couldn't read the engines.")).toBeTruthy();
    expect(addButton().disabled).toBe(true);
  });
});

describe("reading", () => {
  it("reads typing after a pause, and a paste at once", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    renderScreen();
    fireEvent.change(box(), { target: { value: "npx -y @upstash/context7-mcp" } });
    expect(screen.queryByLabelText("Name")).toBeNull();
    await act(async () => void (await vi.advanceTimersByTimeAsync(600)));
    expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe("context7");
  });

  it("Enter on a line that reads moves focus to Name", async () => {
    renderScreen();
    fireEvent.change(box(), { target: { value: "npx -y @upstash/context7-mcp" } });
    fireEvent.keyDown(box(), { key: "Enter" });
    expect(document.activeElement).toBe(screen.getByLabelText("Name"));
  });

  it("an empty name asks for one and asks the judge nothing", async () => {
    const { api: a } = renderScreen();
    paste("npx -y @upstash/context7-mcp");
    await screen.findByText("Adds to Claude Code, Codex, Gemini CLI and Antigravity CLI.");
    a.check.mockClear();
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    fireEvent.change(screen.getByLabelText("Name"), { target: { value: "" } });
    await act(async () => void (await vi.advanceTimersByTimeAsync(1_000)));
    expect(screen.getByText("Give the server a name.")).toBeTruthy();
    expect(a.check).not.toHaveBeenCalled();
    expect(addButton().disabled).toBe(true);
  });

  it("a tick the person cleared stays cleared when the next verdict lands", async () => {
    const { api: a } = renderScreen();
    paste("npx -y @upstash/context7-mcp");
    fireEvent.click(await screen.findByRole("checkbox", { name: "Codex" }));
    expect((screen.getByRole("checkbox", { name: "Codex" }) as HTMLInputElement).checked).toBe(false);
    await act(async () => void window.dispatchEvent(new Event("focus")));
    await vi.waitFor(() => expect(a.check).toHaveBeenCalledTimes(2));
    await screen.findByText("Adds to Claude Code, Gemini CLI and Antigravity CLI.");
    expect((screen.getByRole("checkbox", { name: "Codex" }) as HTMLInputElement).checked).toBe(false);
  });

  it("Cancel discards the draft: nothing is kept in storage or preferences", async () => {
    const set = vi.spyOn(Storage.prototype, "setItem");
    const { onCancel } = renderScreen();
    paste("npx -y @upstash/context7-mcp");
    await screen.findByText("Hanger read a command server.");
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onCancel).toHaveBeenCalled();
    expect(set).not.toHaveBeenCalled();
    expect(invoke).not.toHaveBeenCalled();
    set.mockRestore();
  });
});

describe("Add", () => {
  it("writes the ticked engines in order, with the entry as edited and the repository, once", async () => {
    takes = { "gemini-cli": "needs_trust", "antigravity-cli": "no_entry_write" };
    const { api: a } = renderScreen({ repository: { path: "/repo" } });
    paste("npx -y @upstash/context7-mcp");
    await screen.findByText("Adds to Claude Code and Codex.");
    fireEvent.change(screen.getByLabelText("Name"), { target: { value: "ctx" } });
    await vi.waitFor(() => expect(a.check).toHaveBeenCalledTimes(2), { timeout: 3_000 });
    await vi.waitFor(() => expect(addButton().disabled).toBe(false), { timeout: 3_000 });
    fireEvent.click(addButton());
    await vi.waitFor(() => expect(a.add).toHaveBeenCalledTimes(2));
    expect(a.add.mock.calls.map((c) => c[0])).toEqual(["claude-code", "codex"]);
    expect(a.add.mock.calls[0][1]).toMatchObject({ name: "ctx", launch: { kind: "command", command: "npx" } });
    expect(a.add.mock.calls[0][2]).toBe("/repo");
    expect(a.add.mock.calls[0][3]).toBeUndefined();
  });
});

describe("what the mutation pass found loose", () => {
  it("keeps Add off while an earlier verdict is stale, not only before the first", async () => {
    const { api: a } = renderScreen();
    paste("npx -y @upstash/context7-mcp");
    await screen.findByText("Adds to Claude Code, Codex, Gemini CLI and Antigravity CLI.");
    expect(addButton().disabled).toBe(false);
    let settle!: (c: NewServerCheck) => void;
    checkImpl = () => new Promise((res) => (settle = res));
    fireEvent.change(screen.getByLabelText("Name"), { target: { value: "ctx" } });
    await vi.waitFor(() => expect(a.check).toHaveBeenCalledTimes(2), { timeout: 3_000 });
    expect(addButton().disabled).toBe(true);
    await act(async () => settle(answer()));
    expect(addButton().disabled).toBe(false);
  });

  it("reading the same text again keeps what the person edited on the card", async () => {
    renderScreen();
    paste("npx -y @upstash/context7-mcp");
    fireEvent.change(await screen.findByLabelText("Name"), { target: { value: "mine" } });
    fireEvent.keyDown(box(), { key: "Enter" });
    expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe("mine");
  });

  it("with every engine cleared, says to choose one and keeps Add off", async () => {
    takes = {};
    renderScreen();
    paste("npx -y @upstash/context7-mcp");
    await screen.findByText("Adds to Claude Code, Codex, Gemini CLI and Antigravity CLI.");
    for (const name of ["Claude Code", "Codex", "Gemini CLI", "Antigravity CLI"]) fireEvent.click(screen.getByRole("checkbox", { name }));
    expect(screen.getByText("Choose at least one engine.")).toBeTruthy();
    expect(addButton().disabled).toBe(true);
  });

  it("a paste that does not read takes the card away", async () => {
    renderScreen();
    paste("npx -y @upstash/context7-mcp");
    await screen.findByLabelText("Name");
    paste("cd x && npx y");
    expect(await screen.findByText(PASTE_REFUSAL_LINES.shell_syntax!)).toBeTruthy();
    expect(screen.queryByLabelText("Name")).toBeNull();
    expect(screen.queryByText("Add to")).toBeNull();
  });
});

describe("the caption is announced, and Add points at it while it is off", () => {
  it("is a status for the checking line, the five-second line and the adds-to line", async () => {
    let settle!: (c: NewServerCheck) => void;
    checkImpl = () => new Promise((res) => (settle = res));
    renderScreen();
    paste("npx -y @upstash/context7-mcp");
    expect((await screen.findByText("Checking what each engine takes.")).getAttribute("role")).toBe("status");
    await act(async () => settle(answer()));
    expect(screen.getByText("Adds to Claude Code, Codex, Gemini CLI and Antigravity CLI.").getAttribute("role")).toBe("status");
  });

  it("the couldn't-check line is a status too", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    checkImpl = () => new Promise(() => {});
    renderScreen();
    paste("npx -y @upstash/context7-mcp");
    await act(async () => void (await vi.advanceTimersByTimeAsync(5_000)));
    expect(screen.getByText("Hanger couldn't check the engines.").getAttribute("role")).toBe("status");
  });

  it("Add is described by the caption that says why it is off, and by nothing when it is on", async () => {
    takes = { "claude-code": "no_entry_write", codex: "no_entry_write", "gemini-cli": "no_entry_write", "antigravity-cli": "no_entry_write" };
    renderScreen();
    paste("npx -y @upstash/context7-mcp");
    const why = await screen.findByText("No engine can take this server.");
    expect(addButton().disabled).toBe(true);
    expect(addButton().getAttribute("aria-describedby")).toBe(why.id);
    cleanup();
    takes = {};
    renderScreen();
    paste("npx -y @upstash/context7-mcp");
    await screen.findByText("Adds to Claude Code, Codex, Gemini CLI and Antigravity CLI.");
    expect(addButton().disabled).toBe(false);
    expect(addButton().getAttribute("aria-describedby")).toBeNull();
  });
});

describe("a refusal of the entry itself is said once, under its field", () => {
  const ALL_SECRET = { "claude-code": "secret_in_entry", codex: "secret_in_entry", "gemini-cli": "secret_in_entry", "antigravity-cli": "secret_in_entry" };

  it("a secret-shaped name: its own line under Name, no engine row repeating a secret-in-a-value line, the caption says to fix the field", async () => {
    takes = ALL_SECRET;
    fields = [{ field: "name", code: "secret_in_entry" }];
    renderScreen({ repository: { path: "/repo" } });
    paste("npx -y @upstash/context7-mcp");
    const own = await screen.findAllByText(FIELD_LINES.secretName);
    expect(own).toHaveLength(1);
    expect(screen.queryByText(addLine("secret_in_entry", { engine: "Codex", server: "context7" }))).toBeNull();
    expect(screen.queryByText(/Move the secret into a shell variable/)).toBeNull();
    const caption = screen.getByText("Fix what's marked above to add this server.");
    expect(caption.getAttribute("role")).toBe("status");
    expect(addButton().getAttribute("aria-describedby")).toBe(caption.id);
    expect(screen.getByRole("checkbox", { name: "Codex" }).getAttribute("aria-describedby")).toBe(caption.id);
    // Neither blames the engines, nor offers Global as the way out: the field is the same in both.
    expect(screen.queryByText("No engine can take this server in this repository.")).toBeNull();
    expect(screen.queryByRole("button", { name: "Save in Global" })).toBeNull();
  });

  it("a name that breaks the name rule is the same", async () => {
    takes = { "claude-code": "name_refused", codex: "name_refused", "gemini-cli": "name_refused", "antigravity-cli": "name_refused" };
    fields = [{ field: "name", code: "name_refused" }];
    renderScreen();
    paste("npx -y @upstash/context7-mcp");
    const rule = addLine("name_refused", { engine: "", server: "" });
    expect(await screen.findAllByText(rule)).toHaveLength(1);
    expect(screen.getByText("Fix what's marked above to add this server.")).toBeTruthy();
    expect(screen.queryByText("No engine can take this server.")).toBeNull();
  });

  it("an engine's own limit, with no field refused, is still on its row", async () => {
    takes = { "claude-code": "no_entry_write" };
    renderScreen();
    paste("npx -y @upstash/context7-mcp");
    expect(await screen.findByText(addLine("no_entry_write", { engine: "Claude Code", server: "context7" }))).toBeTruthy();
    expect(screen.queryByText("Fix what's marked above to add this server.")).toBeNull();
  });
});
